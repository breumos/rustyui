//! The reactive runtime.
//!
//! Values live here, on the main thread and outside GPUI. Every value has a version number. While a
//! widget is built, the runtime notes which values it reads and at which version. A write marks the
//! readers of a value, and once per event [`flush`] tells GPUI which widgets to draw again.
//!
//! User code (builders, comparisons, destructors) may call back into the runtime, so it never runs
//! while [`RUNTIME`] is borrowed.

use crate::{AnyView, Callback, State};
use gpui::{
    AnyElement, App, AppContext, AsyncApp, Bounds, Context, Element, ElementId, Entity, EntityId,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Render, Window,
};
use std::{
    any::Any,
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    panic::Location,
    rc::Rc,
};

const BUSY: &str = "this value is already in use: leave the closure of with() or update() before \
                    you change the same value again";
const GONE: &str = "this state belonged to a widget that is no longer on screen";
const NO_APP: &str = "no app is running on this thread";

pub(crate) type ValueId = u64;
type Place = &'static Location<'static>;

thread_local! {
    static RUNTIME: RefCell<Runtime> = RefCell::default();
    /// Who is reading right now, innermost last. `None` is a reader that is not tracked.
    static READERS: RefCell<Vec<Option<Tracker>>> = const { RefCell::new(Vec::new()) };
    /// The widgets being built, innermost last.
    static BUILDING: RefCell<Vec<Rc<RefCell<Memory>>>> = const { RefCell::new(Vec::new()) };
    /// The `#[hook]` calls being run, outermost first.
    static HOOKS: RefCell<Vec<Place>> = const { RefCell::new(Vec::new()) };
    /// Collects `on_cleanup` calls while an effect runs.
    static CLEANUPS: RefCell<Option<Vec<Cleanup>>> = const { RefCell::new(None) };
}

#[derive(Default)]
struct Runtime {
    app: Option<AsyncApp>,
    next_id: ValueId,
    values: HashMap<ValueId, Rc<Value>>,
    /// Atoms and derived values, by the address of their `static`.
    globals: HashMap<usize, ValueId>,
    /// What each widget read when it was last built.
    widgets: HashMap<EntityId, Vec<Seen>>,
    /// Widgets that read something that changed since the last flush.
    pending: HashSet<EntityId>,
    flush_scheduled: bool,
    running_tasks: usize,
    /// Values of removed widgets, kept because a running task may still use them.
    retained: Vec<ValueId>,
}

/// The data of a value. Only the code that made it knows the type.
type Data = RefCell<Box<dyn Any>>;

struct Value {
    data: Data,
    version: Cell<u64>,
    readers: RefCell<HashSet<Reader>>,
    derived: Option<Derivation>,
}

/// How a derived value is calculated, and from what.
struct Derivation {
    /// Calculates the value and stores it. Returns whether it changed.
    compute: Box<dyn Fn(&Data) -> bool>,
    stale: Cell<bool>,
    inputs: RefCell<Vec<Seen>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Reader {
    Widget(EntityId),
    Derived(ValueId),
}

struct Tracker {
    reader: Reader,
    seen: Vec<Seen>,
}

/// A value that was read, and its version at that moment.
#[derive(Clone, Copy)]
struct Seen {
    id: ValueId,
    version: u64,
}

fn with_runtime<R>(f: impl FnOnce(&mut Runtime) -> R) -> R {
    RUNTIME.with(|runtime| f(&mut runtime.borrow_mut()))
}

/// Starts the runtime for an app. Atoms begin at their first value again.
pub(crate) fn install(cx: &mut App) {
    let app = cx.to_async();
    let old = with_runtime(|runtime| {
        // Ids are never reused, so leftovers of an earlier app cannot touch this one's values.
        let next_id = runtime.next_id;
        std::mem::replace(
            runtime,
            Runtime {
                app: Some(app),
                next_id,
                ..Runtime::default()
            },
        )
    });
    drop(old);
}

pub(crate) fn app() -> AsyncApp {
    with_runtime(|runtime| runtime.app.clone()).expect(NO_APP)
}

// ---------------------------------------------------------------------------------------------
// Values
// ---------------------------------------------------------------------------------------------

fn add_value(data: Box<dyn Any>, derived: Option<Derivation>) -> ValueId {
    with_runtime(|runtime| {
        runtime.next_id += 1;
        let id = runtime.next_id;
        let value = Value {
            data: RefCell::new(data),
            version: Cell::new(0),
            readers: RefCell::default(),
            derived,
        };
        runtime.values.insert(id, Rc::new(value));
        id
    })
}

pub(crate) fn add_plain<T: 'static>(value: T) -> ValueId {
    add_value(Box::new(value), None)
}

/// Adds a value that is calculated from others. It is stored as `Option<T>`, empty until first read.
pub(crate) fn add_derived<T: PartialEq + 'static>(calculate: fn() -> T) -> ValueId {
    let compute = move |data: &Data| {
        let new: Box<dyn Any> = Box::new(Some(calculate()));
        let changed = data.borrow().downcast_ref::<Option<T>>() != new.downcast_ref();
        if changed {
            drop(data.replace(new));
        }
        changed
    };
    add_value(
        Box::new(None::<T>),
        Some(Derivation {
            compute: Box::new(compute),
            stale: Cell::new(true),
            inputs: RefCell::default(),
        }),
    )
}

/// The value behind the `static` at `address`, made on first use.
pub(crate) fn global(address: usize, make: impl FnOnce() -> ValueId) -> ValueId {
    if let Some(id) = with_runtime(|runtime| runtime.globals.get(&address).copied()) {
        return id;
    }
    let id = make();
    with_runtime(|runtime| runtime.globals.insert(address, id));
    id
}

fn find(id: ValueId) -> Option<Rc<Value>> {
    with_runtime(|runtime| runtime.values.get(&id).cloned())
}

#[track_caller]
fn expect_value(id: ValueId) -> Rc<Value> {
    find(id).expect(GONE)
}

fn downcast<T: 'static>(data: &dyn Any) -> &T {
    data.downcast_ref().expect("a value keeps its type")
}

/// Reads a value and subscribes the current reader to it.
#[track_caller]
pub(crate) fn read<T: 'static, R>(id: ValueId, f: impl FnOnce(&T) -> R) -> R {
    let value = expect_value(id);
    subscribe(id, &value);
    let data = value.data.try_borrow().expect(BUSY);
    f(downcast(&**data))
}

/// Like [`read`], for the part of a value that a bound field points at. `f` must not change it.
#[track_caller]
pub(crate) fn read_part<T: 'static, R>(id: ValueId, f: impl FnOnce(&mut T) -> R) -> R {
    let value = expect_value(id);
    subscribe(id, &value);
    let mut data = value.data.try_borrow_mut().expect(BUSY);
    f(data.downcast_mut().expect("a value keeps its type"))
}

#[track_caller]
pub(crate) fn write<T: 'static, R>(id: ValueId, f: impl FnOnce(&mut T) -> R) -> R {
    assert!(
        READERS.with(|readers| readers.borrow().is_empty()),
        "state changed while building the screen: change it in an event or in use_effect"
    );
    let value = expect_value(id);
    let result = {
        let mut data = value.data.try_borrow_mut().expect(BUSY);
        f(data.downcast_mut().expect("a value keeps its type"))
    };
    value.version.set(value.version.get() + 1);
    mark_readers(&value);
    schedule_flush();
    result
}

// ---------------------------------------------------------------------------------------------
// Tracking
// ---------------------------------------------------------------------------------------------

/// Takes the tracker off the stack again, also when the code being tracked panics.
struct ReaderGuard;

impl ReaderGuard {
    fn push(tracker: Option<Tracker>) -> Self {
        READERS.with(|readers| readers.borrow_mut().push(tracker));
        Self
    }

    fn finish(self) -> Vec<Seen> {
        let tracker = READERS.with(|readers| readers.borrow_mut().pop());
        std::mem::forget(self);
        tracker.flatten().map(|t| t.seen).unwrap_or_default()
    }
}

impl Drop for ReaderGuard {
    fn drop(&mut self) {
        let _ = READERS.try_with(|readers| readers.borrow_mut().pop());
    }
}

/// Runs `f` and returns which values it read.
fn track<R>(reader: Reader, f: impl FnOnce() -> R) -> (R, Vec<Seen>) {
    let guard = ReaderGuard::push(Some(Tracker {
        reader,
        seen: Vec::new(),
    }));
    let result = f();
    (result, guard.finish())
}

/// Runs `f` without subscribing anyone to what it reads.
pub(crate) fn untracked<R>(f: impl FnOnce() -> R) -> R {
    let _guard = ReaderGuard::push(None);
    f()
}

/// Runs `f` for a GPUI view, and draws the view again when something it read changes.
pub(crate) fn track_view<R>(view: EntityId, f: impl FnOnce() -> R) -> R {
    let reader = Reader::Widget(view);
    let (result, seen) = track(reader, f);
    let kept: HashSet<_> = seen.iter().map(|seen| seen.id).collect();
    let mut before = with_runtime(|runtime| runtime.widgets.insert(view, seen)).unwrap_or_default();
    before.retain(|seen| !kept.contains(&seen.id));
    unsubscribe(reader, &before);
    result
}

fn subscribe(id: ValueId, value: &Value) {
    let version = refresh(value, id);
    READERS.with(|readers| {
        if let Some(Some(tracker)) = readers.borrow_mut().last_mut() {
            value.readers.borrow_mut().insert(tracker.reader);
            tracker.seen.push(Seen { id, version });
        }
    });
}

fn resubscribe(reader: Reader, seen: &[Seen]) {
    for value in seen.iter().filter_map(|seen| find(seen.id)) {
        value.readers.borrow_mut().insert(reader);
    }
}

fn unsubscribe(reader: Reader, seen: &[Seen]) {
    for value in seen.iter().filter_map(|seen| find(seen.id)) {
        value.readers.borrow_mut().remove(&reader);
    }
}

/// Whether any of these values is different from when it was read, or is gone.
fn any_changed(seen: &[Seen]) -> bool {
    seen.iter()
        .any(|seen| find(seen.id).is_none_or(|value| refresh(&value, seen.id) != seen.version))
}

/// Brings a derived value up to date and returns its version. It is only calculated again if
/// something it read really changed.
fn refresh(value: &Value, id: ValueId) -> u64 {
    if let Some(derivation) = &value.derived
        && derivation.stale.replace(false)
    {
        let reader = Reader::Derived(id);
        let inputs = derivation.inputs.borrow().clone();
        if inputs.is_empty() || any_changed(&inputs) {
            let (changed, inputs) = track(reader, || (derivation.compute)(&value.data));
            derivation.inputs.replace(inputs);
            if changed {
                value.version.set(value.version.get() + 1);
            }
        } else {
            // Marking it stale ended its subscriptions, and calculating is what renews them.
            resubscribe(reader, &inputs);
        }
    }
    value.version.get()
}

/// Marks everything that depends on this value. The subscriptions end here and are renewed when the
/// reader looks at the value again.
fn mark_readers(value: &Value) {
    let readers = std::mem::take(&mut *value.readers.borrow_mut());
    for reader in readers {
        match reader {
            Reader::Widget(widget) => {
                with_runtime(|runtime| runtime.pending.insert(widget));
            }
            Reader::Derived(id) => {
                if let Some(value) = find(id)
                    && let Some(derivation) = &value.derived
                    && !derivation.stale.replace(true)
                {
                    mark_readers(&value);
                }
            }
        }
    }
}

fn schedule_flush() {
    let app = with_runtime(|runtime| {
        if runtime.pending.is_empty() || runtime.flush_scheduled {
            return None;
        }
        runtime.flush_scheduled = true;
        runtime.app.clone()
    });
    if let Some(app) = app {
        app.spawn(async move |cx| cx.update(flush)).detach();
    }
}

/// Runs once after all the writes of an event, so a widget is drawn again once at most, and not at
/// all if what it read turned out the same.
fn flush(cx: &mut App) {
    let pending = with_runtime(|runtime| {
        runtime.flush_scheduled = false;
        std::mem::take(&mut runtime.pending)
    });
    for widget in pending {
        let Some(seen) = with_runtime(|runtime| runtime.widgets.get(&widget).cloned()) else {
            continue;
        };
        if any_changed(&seen) {
            cx.notify(widget);
        } else {
            resubscribe(Reader::Widget(widget), &seen);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// What a widget keeps between builds
// ---------------------------------------------------------------------------------------------

/// The state of one widget on the screen. It is dropped when the widget is removed.
#[derive(Default)]
struct Memory {
    entity: Option<EntityId>,
    /// One entry per `use_*` call, found by where the call stands in the source code.
    slots: HashMap<Vec<Place>, Box<dyn Any>>,
    used: HashSet<Vec<Place>>,
    /// The newest version of each callback prop.
    callbacks: HashMap<&'static str, ValueId>,
    values: Vec<ValueId>,
    effects: Vec<EffectCleanups>,
}

impl Drop for Memory {
    fn drop(&mut self) {
        for effect in &self.effects {
            effect.close();
        }
        // The thread may be ending, and then there is nothing left to tidy up.
        let _ = RUNTIME.try_with(|runtime| {
            let entity = self.entity;
            let seen = entity.and_then(|id| runtime.borrow_mut().widgets.remove(&id));
            if let (Some(entity), Some(seen)) = (entity, seen) {
                unsubscribe(Reader::Widget(entity), &seen);
            }
            let removed: Vec<_> = {
                let mut runtime = runtime.borrow_mut();
                if runtime.running_tasks > 0 {
                    runtime.retained.append(&mut self.values);
                }
                let values = self.values.iter();
                values.filter_map(|id| runtime.values.remove(id)).collect()
            };
            drop(removed);
        });
    }
}

fn memory() -> Rc<RefCell<Memory>> {
    BUILDING
        .with(|building| building.borrow().last().cloned())
        .expect(
            "use_* functions only work while a widget is being built, not in an event or a task. A \
             function that calls them must be a widget: add #[widget] above it",
        )
}

/// Keeps `HOOKS` right while a `#[hook]` function runs.
#[doc(hidden)]
pub struct HookScope(());

impl Drop for HookScope {
    fn drop(&mut self) {
        let _ = HOOKS.try_with(|hooks| hooks.borrow_mut().pop());
    }
}

/// Everything until the scope is dropped belongs to the hook called at `place`.
#[doc(hidden)]
pub fn hook_scope(place: Place) -> HookScope {
    HOOKS.with(|hooks| hooks.borrow_mut().push(place));
    HookScope(())
}

/// What the `use_*` call at `place` keeps between builds, made by `init` the first time.
#[track_caller]
pub(crate) fn slot<V: Clone + 'static>(place: Place, init: impl FnOnce() -> V) -> V {
    let memory = memory();
    let mut key = HOOKS.with(|hooks| hooks.borrow().clone());
    key.push(place);
    let first_use = memory.borrow_mut().used.insert(key.clone());
    assert!(
        first_use,
        "the use_* call at {place} ran twice in one widget, so its two states cannot be told apart. \
         If it is in a function you use more than once, add #[widget] above that function. If it is \
         in a loop, make each item its own #[widget]. If the function only helps with state, add \
         #[hook] above it"
    );
    if let Some(value) = memory.borrow().slots.get(&key) {
        return downcast::<V>(&**value).clone();
    }
    let value = init();
    memory
        .borrow_mut()
        .slots
        .insert(key, Box::new(value.clone()));
    value
}

/// Frees the value when the current widget is removed.
pub(crate) fn owned(id: ValueId) -> ValueId {
    memory().borrow_mut().values.push(id);
    id
}

/// A copyable function that always calls the newest version of a callback prop.
#[doc(hidden)]
pub struct Latest<A: 'static>(State<Callback<A>>);

impl<A> Clone for Latest<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for Latest<A> {}

impl<A: 'static> Latest<A> {
    pub fn call(&self, value: A) {
        let callback = untracked(|| read(self.0.id(), Callback::<A>::clone));
        callback.call(value);
    }
}

#[doc(hidden)]
pub fn latest<A: 'static>(name: &'static str, callback: Callback<A>) -> Latest<A> {
    let memory = memory();
    let known = memory.borrow().callbacks.get(name).copied();
    let id = match known {
        Some(id) => {
            // Not a write: nobody draws a callback, so nothing has to be drawn again.
            drop(expect_value(id).data.replace(Box::new(callback)));
            id
        }
        None => {
            let id = owned(add_plain(callback));
            memory.borrow_mut().callbacks.insert(name, id);
            id
        }
    };
    Latest(State::from_id(id))
}

// ---------------------------------------------------------------------------------------------
// Effects and tasks
// ---------------------------------------------------------------------------------------------

type Cleanup = Box<dyn FnOnce()>;

/// The clean-up work of one effect. It is `None` once the widget is gone.
#[derive(Clone)]
pub(crate) struct EffectCleanups(Rc<RefCell<Option<Vec<Cleanup>>>>);

impl EffectCleanups {
    /// Clean-up work that also runs when the current widget is removed.
    pub(crate) fn for_widget() -> Self {
        let cleanups = Self(Rc::new(RefCell::new(Some(Vec::new()))));
        memory().borrow_mut().effects.push(cleanups.clone());
        cleanups
    }

    /// Cleans up after the previous run, then runs `effect`. Does nothing if the widget is gone.
    pub(crate) fn run(&self, effect: impl FnOnce()) {
        let Some(previous) = self.0.replace(Some(Vec::new())) else {
            self.0.replace(None);
            return;
        };
        previous.into_iter().for_each(|cleanup| cleanup());

        CLEANUPS.set(Some(Vec::new()));
        effect();
        let new = CLEANUPS.take().unwrap_or_default();
        self.0.replace(Some(new));
    }

    fn close(&self) {
        let cleanups = self.0.take().unwrap_or_default();
        cleanups.into_iter().for_each(|cleanup| cleanup());
    }
}

#[track_caller]
pub(crate) fn add_cleanup(cleanup: Cleanup) {
    CLEANUPS.with_borrow_mut(|cleanups| {
        cleanups
            .as_mut()
            .expect("on_cleanup only works inside use_effect")
            .push(cleanup);
    });
}

/// Keeps the values of removed widgets alive until the last task is done.
struct TaskGuard;

impl TaskGuard {
    fn new() -> Self {
        with_runtime(|runtime| runtime.running_tasks += 1);
        Self
    }
}

impl Drop for TaskGuard {
    fn drop(&mut self) {
        let _ = RUNTIME.try_with(|runtime| {
            let removed: Vec<_> = {
                let mut runtime = runtime.borrow_mut();
                runtime.running_tasks = runtime.running_tasks.saturating_sub(1);
                if runtime.running_tasks > 0 {
                    return;
                }
                let retained = std::mem::take(&mut runtime.retained);
                let ids = retained.iter();
                ids.filter_map(|id| runtime.values.remove(id)).collect()
            };
            drop(removed);
        });
    }
}

/// Runs a future on the main thread. State stays usable in it even if its widget is removed.
pub(crate) fn spawn(future: impl Future<Output = ()> + 'static) {
    let guard = TaskGuard::new();
    app()
        .spawn(async move |_| {
            let _guard = guard;
            future.await;
        })
        .detach();
}

/// How many values of removed widgets are still kept for running tasks.
#[cfg(feature = "testing")]
pub(crate) fn retained_values() -> usize {
    with_runtime(|runtime| runtime.retained.len())
}

// ---------------------------------------------------------------------------------------------
// Mounting into GPUI
// ---------------------------------------------------------------------------------------------

/// The props of a widget, and how to build it from them. `#[widget]` implements this.
#[doc(hidden)]
pub trait Widget: Sized + 'static {
    fn build(self, window: &mut Window, cx: &mut App) -> AnyView;
}

/// Places a widget on the screen. It gets its own state and is drawn again on its own.
#[doc(hidden)]
pub fn mount<W: Widget>(widget: W) -> AnyView {
    AnyView(MountedWidget(Some(widget)).into_any_element())
}

/// Like [`mount`], for a closure, which also gets GPUI's window and context.
///
/// Built-in widgets use it to reach GPUI. It is also for content that is built later than its
/// parent, such as the rows of a virtual list: without it, reads in there would not be tracked.
pub(crate) fn mount_fn(build: impl FnOnce(&mut Window, &mut App) -> AnyView + 'static) -> AnyView {
    struct FromFn<F>(F);
    impl<F: FnOnce(&mut Window, &mut App) -> AnyView + 'static> Widget for FromFn<F> {
        fn build(self, window: &mut Window, cx: &mut App) -> AnyView {
            (self.0)(window, cx)
        }
    }
    mount(FromFn(build))
}

/// The GPUI entity behind one widget on the screen.
struct Host<W> {
    memory: Rc<RefCell<Memory>>,
    /// The parent passes new props each time it is drawn.
    props: Option<W>,
}

struct BuildGuard;

impl Drop for BuildGuard {
    fn drop(&mut self) {
        let _ = BUILDING.try_with(|building| building.borrow_mut().pop());
    }
}

impl<W: Widget> Render for Host<W> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity_id();
        {
            let mut memory = self.memory.borrow_mut();
            memory.used.clear();
            memory.entity = Some(entity);
        }
        let props = self
            .props
            .take()
            .expect("the parent passes props on every build");
        BUILDING.with(|building| building.borrow_mut().push(self.memory.clone()));
        let _guard = BuildGuard;
        track_view(entity, || props.build(window, cx)).0
    }
}

/// Finds or makes the [`Host`] for its place on the screen, and draws it there.
struct MountedWidget<W>(Option<W>);

impl<W: Widget> Element for MountedWidget<W> {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(ElementId::Name(std::any::type_name::<W>().into()))
    }

    fn source_location(&self) -> Option<Place> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let id = id.expect("the element has an id");
        let host = window.with_element_state(id, |host: Option<Entity<Host<W>>>, _| {
            let host = host.unwrap_or_else(|| {
                cx.new(|_| Host {
                    memory: Rc::default(),
                    props: None,
                })
            });
            (host.clone(), host)
        });
        host.update(cx, |host, _| host.props = self.0.take());
        let mut element = host.into_any_element();
        (element.request_layout(window, cx), element)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        element: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        element.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        element: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}

/// Gives a child its own identity, so state follows it when its siblings change.
pub(crate) struct Slot {
    key: ElementId,
    child: AnyElement,
}

impl Slot {
    pub(crate) fn new(key: impl Into<ElementId>, child: AnyElement) -> Self {
        Self {
            key: key.into(),
            child,
        }
    }
}

impl Element for Slot {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.key.clone())
    }

    fn source_location(&self) -> Option<Place> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
