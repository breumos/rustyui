//! The reactive runtime.
//!
//! Values live here, on the main thread and outside GPUI. Every value has a version number. While a
//! widget is built, the runtime notes which values it reads and at which version. A write marks the
//! readers of a value, and once per event [`flush`] tells GPUI which widgets to draw again.
//!
//! User code (builders, comparisons, destructors) may call back into the runtime, so it never runs
//! while [`RUNTIME`] is borrowed.

use crate::{Callback, State, effects::Effect};
use gpui::{App, AsyncApp, EntityId};
use std::{
    any::Any,
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap, HashSet, hash_map::Entry},
    future::poll_fn,
    hash::{BuildHasherDefault, Hash, Hasher},
    panic::Location,
    pin::pin,
    rc::Rc,
    sync::{Mutex, PoisonError},
    thread::{self, LocalKey, ThreadId},
};

const BUSY: &str = "this value is already in use: leave the closure of with() or update() before \
                    you change the same value again";
const BUSY_PART: &str = "a field made with bind() cannot be read inside with() or update() of the \
                         same value: make the input after that closure";
const GONE: &str = "this state belonged to a widget that is no longer on screen";
const NO_APP: &str = "no app is running on this thread";
const OTHER_THREAD: &str = "atoms and state only work on the thread of the app: let the other \
                            thread return its result, and set the state from spawn(..)";
const CYCLE: &str = "a derived value cannot be calculated from itself";

/// The thread of the app that [`claim_thread`] was called for.
static APP_THREAD: Mutex<Option<ThreadId>> = Mutex::new(None);

pub(crate) type ValueId = u64;
pub(crate) type TaskId = u64;
pub(crate) type Place = &'static Location<'static>;

type FastMap<K, V> = HashMap<K, V, BuildHasherDefault<FastHasher>>;
type FastSet<K> = HashSet<K, BuildHasherDefault<FastHasher>>;

/// The hash of `rustc-hash`, for keys that the runtime makes itself. It is much cheaper than the
/// default, which guards against keys that are chosen to collide.
#[derive(Default)]
struct FastHasher(u64);

impl Hasher for FastHasher {
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks();
        for &word in words {
            self.write_u64(u64::from_le_bytes(word));
        }
        for &byte in rest {
            self.write_u64(u64::from(byte));
        }
    }

    fn write_u64(&mut self, word: u64) {
        self.0 = self
            .0
            .wrapping_add(word)
            .wrapping_mul(0xf135_7aea_2e62_a9c5);
    }

    fn write_u32(&mut self, word: u32) {
        self.write_u64(u64::from(word));
    }

    fn write_usize(&mut self, word: usize) {
        self.write_u64(word as u64);
    }

    fn finish(&self) -> u64 {
        // The high bits are the best mixed, and a map picks a bucket by the low ones.
        self.0.rotate_left(26)
    }
}

thread_local! {
    static RUNTIME: RefCell<Runtime> = RefCell::default();
    /// Who is reading right now, innermost last. `None` is a reader that is not tracked.
    static READERS: RefCell<Vec<Option<Tracker>>> = const { RefCell::new(Vec::new()) };
    /// The list of an earlier [`Tracker`], empty, for the next one: each widget makes one in every
    /// drawing.
    static SPARE: Cell<Vec<Seen>> = const { Cell::new(Vec::new()) };
    /// The widgets being built, innermost last.
    static BUILDING: RefCell<Vec<Rc<RefCell<Memory>>>> = const { RefCell::new(Vec::new()) };
    /// The `#[hook]` calls being run, outermost first.
    static HOOKS: RefCell<Vec<Call>> = const { RefCell::new(Vec::new()) };
    /// The derived values that are being brought up to date, innermost last.
    static REFRESHING: RefCell<Vec<ValueId>> = const { RefCell::new(Vec::new()) };
    /// The widgets whose code is running or whose children are placed, innermost last.
    static SCOPES: RefCell<Vec<Rc<Scope>>> = const { RefCell::new(Vec::new()) };
}

#[derive(Default)]
struct Runtime {
    app: Option<AsyncApp>,
    next_id: ValueId,
    values: FastMap<ValueId, Rc<Value>>,
    /// Atoms and derived values, by the address of their `static`.
    globals: FastMap<usize, ValueId>,
    /// What each widget read when it was last built.
    widgets: FastMap<EntityId, Vec<Seen>>,
    /// Widgets that read something that changed since the last flush.
    pending: FastSet<EntityId>,
    flush_scheduled: bool,
    /// [`flush`] told GPUI to draw again, and no widget has been built since.
    undrawn: bool,
    last_task: TaskId,
    running_tasks: BTreeSet<TaskId>,
    /// The values of each [`Scope`] that ended since the last [`free_values`]. Clean-ups may still
    /// use them.
    removed: Vec<ValueId>,
    /// Values of ended scopes, and the last task that had started when they ended.
    retained: Vec<(TaskId, ValueId)>,
}

/// The data of a value. Only the code that made it knows the type.
type Data = RefCell<Box<dyn Any>>;

struct Value {
    data: Data,
    version: Cell<u64>,
    readers: RefCell<FastSet<Reader>>,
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
    /// Where the reads of the innermost [`note_reads`] start.
    start: usize,
}

impl Tracker {
    /// Whether the value was just read. Nothing changes during a build, so the reader is then
    /// subscribed to it already, and its version is known.
    fn just_saw(&self, id: ValueId) -> bool {
        // Only the last few, so that a widget that reads many values does not look through all.
        let last = self.seen[self.start..].iter().rev().take(4);
        last.into_iter()
            .any(|seen| seen.id == id && seen.part_changed.is_none())
    }
}

/// A value that was read, and its version at that moment.
#[derive(Clone)]
pub(crate) struct Seen {
    id: ValueId,
    version: u64,
    /// Of a read in [`select`]: whether what it gave is different now.
    part_changed: Option<Rc<dyn Fn() -> bool>>,
}

impl Seen {
    /// Whether the value was written since, or is gone.
    fn is_old(&self) -> bool {
        find(self.id).is_none_or(|value| refresh(&value, self.id) != self.version)
    }

    /// Whether the reader would read something else now.
    fn changed(&self) -> bool {
        self.is_old() && self.part_changed.as_ref().is_none_or(|changed| changed())
    }
}

/// A value on one of the stacks above, taken off when this is dropped, also after a panic.
struct Pushed<T: 'static>(&'static LocalKey<RefCell<Vec<T>>>);

impl<T> Pushed<T> {
    fn new(stack: &'static LocalKey<RefCell<Vec<T>>>, value: T) -> Self {
        stack.with_borrow_mut(|stack| stack.push(value));
        Self(stack)
    }

    /// Takes the value off now, to use it.
    fn pop(self) -> Option<T> {
        let stack = self.0;
        std::mem::forget(self);
        stack.with_borrow_mut(Vec::pop)
    }
}

impl<T> Drop for Pushed<T> {
    fn drop(&mut self) {
        let _ = self.0.try_with(|stack| stack.borrow_mut().pop());
    }
}

fn with_runtime<R>(f: impl FnOnce(&mut Runtime) -> R) -> R {
    RUNTIME.with(|runtime| f(&mut runtime.borrow_mut()))
}

/// Makes atoms and state stop with a message on every other thread that has no app of its own.
///
/// Tests do not do this. They run in parallel, and one may set an atom before it opens its app.
#[must_use = "it lasts until the guard is dropped"]
pub(crate) fn claim_thread() -> ThreadClaim {
    *app_thread() = Some(thread::current().id());
    ThreadClaim
}

pub(crate) struct ThreadClaim;

impl Drop for ThreadClaim {
    fn drop(&mut self) {
        *app_thread() = None;
    }
}

fn app_thread() -> std::sync::MutexGuard<'static, Option<ThreadId>> {
    APP_THREAD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Without this, a write from another thread would change a copy that nobody sees.
#[cold]
#[track_caller]
fn expect_app_thread() {
    let other = app_thread().is_some_and(|app| app != thread::current().id());
    assert!(!other, "{OTHER_THREAD}");
}

/// Starts the runtime for an app. Atoms keep what was set before the first app of a thread, and
/// begin at their first value again in the next.
pub(crate) fn install(cx: &mut App) {
    let app = cx.to_async();
    let old = with_runtime(|runtime| {
        if runtime.app.is_none() {
            runtime.app = Some(app);
            return None;
        }
        // Ids are never reused, so leftovers of an earlier app cannot touch this one's values.
        let next = Runtime {
            app: Some(app),
            next_id: runtime.next_id,
            last_task: runtime.last_task,
            ..Runtime::default()
        };
        Some(std::mem::replace(runtime, next))
    });
    drop(old);
}

pub(crate) fn app() -> AsyncApp {
    with_runtime(|runtime| runtime.app.clone()).expect(NO_APP)
}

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
#[track_caller]
pub(crate) fn global(address: usize, make: impl FnOnce() -> ValueId) -> ValueId {
    known(address).unwrap_or_else(|| {
        let id = make();
        with_runtime(|runtime| runtime.globals.insert(address, id));
        id
    })
}

/// The value behind the `static` at `address`, if it was used before.
#[inline(never)]
#[track_caller]
fn known(address: usize) -> Option<ValueId> {
    let (known, app) = with_runtime(|runtime| {
        (
            runtime.globals.get(&address).copied(),
            runtime.app.is_some(),
        )
    });
    if !app {
        expect_app_thread();
    }
    known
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

/// The value to read, with the current reader subscribed to it.
#[inline(never)]
#[track_caller]
fn subscribed(id: ValueId) -> Rc<Value> {
    let value = expect_value(id);
    subscribe(id, &value);
    value
}

/// Reads a value and subscribes the current reader to it.
#[track_caller]
pub(crate) fn read<T: 'static, R>(id: ValueId, f: impl FnOnce(&T) -> R) -> R {
    let value = subscribed(id);
    let data = value.data.try_borrow().expect(BUSY);
    f(downcast(&**data))
}

/// Like [`read`], for the part of a value that a bound field points at. `f` must not change it.
#[track_caller]
pub(crate) fn read_part<T: 'static, R>(id: ValueId, f: impl FnOnce(&mut T) -> R) -> R {
    let value = subscribed(id);
    let mut data = value.data.try_borrow_mut().expect(BUSY_PART);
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

/// Runs `f` and returns which values it read.
fn track<R>(reader: Reader, f: impl FnOnce() -> R) -> (R, Vec<Seen>) {
    let tracker = Tracker {
        reader,
        seen: SPARE.take(),
        start: 0,
    };
    let guard = Pushed::new(&READERS, Some(tracker));
    let result = f();
    let seen = guard.pop().flatten().map(|tracker| tracker.seen);
    (result, seen.unwrap_or_default())
}

/// Runs `f` without subscribing anyone to what it reads.
pub(crate) fn untracked<R>(f: impl FnOnce() -> R) -> R {
    let _guard = Pushed::new(&READERS, None);
    f()
}

/// Runs `f` for a GPUI view, and draws the view again when something it read changes.
pub(crate) fn track_view<R>(view: EntityId, f: impl FnOnce() -> R) -> R {
    let reader = Reader::Widget(view);
    let (result, seen) = track(reader, f);
    note_build(view, seen);
    result
}

/// Notes what a view read when it was built.
#[inline(never)]
fn note_build(view: EntityId, seen: Vec<Seen>) {
    let before = with_runtime(|runtime| {
        // A drawing builds every widget, and no event arrives in the middle of one.
        runtime.undrawn = false;
        // A widget that reads nothing needs no entry.
        if seen.is_empty() {
            SPARE.set(seen);
            return runtime.widgets.remove(&view);
        }
        match runtime.widgets.entry(view) {
            Entry::Occupied(mut entry) => {
                let mut before = entry.insert(seen);
                let same = before.len() == entry.get().len()
                    && before.iter().zip(entry.get()).all(|(a, b)| a.id == b.id);
                if same {
                    before.clear();
                    SPARE.set(before);
                    return None;
                }
                Some(before)
            }
            Entry::Vacant(entry) => {
                entry.insert(seen);
                None
            }
        }
    });
    if let Some(before) = before {
        drop_reads(view, before);
    }
}

/// Ends the subscriptions to what a view read `before`, and did not in its last build.
#[cold]
fn drop_reads(view: EntityId, mut before: Vec<Seen>) {
    with_runtime(|runtime| {
        let now = runtime.widgets.get(&view).map_or(&[][..], Vec::as_slice);
        let kept: FastSet<_> = now.iter().map(|seen| seen.id).collect();
        before.retain(|seen| !kept.contains(&seen.id));
    });
    unsubscribe(Reader::Widget(view), &before);
}

/// Runs `f`, and also returns what the current reader read in it.
pub(crate) fn note_reads<R>(f: impl FnOnce() -> R) -> (R, Vec<Seen>) {
    fn tracker<R: Default>(f: impl FnOnce(&mut Tracker) -> R) -> R {
        READERS.with_borrow_mut(|readers| match readers.last_mut() {
            Some(Some(tracker)) => f(tracker),
            _ => R::default(),
        })
    }
    let around = tracker(|it| std::mem::replace(&mut it.start, it.seen.len()));
    let result = f();
    let seen = tracker(|it| {
        let start = std::mem::replace(&mut it.start, around);
        it.seen[start..].to_vec()
    });
    (result, seen)
}

/// Whether reading these values again gives the same. The current reader is then subscribed to
/// them, as if it had read them.
pub(crate) fn still_the_same(seen: &[Seen]) -> bool {
    if any_changed(seen) {
        return false;
    }
    for seen in seen {
        if let Some(value) = find(seen.id) {
            READERS.with_borrow_mut(|readers| {
                if let Some(Some(tracker)) = readers.last_mut() {
                    value.readers.borrow_mut().insert(tracker.reader);
                    tracker.seen.push(seen.clone());
                }
            });
        }
    }
    true
}

/// Runs `look`. What the current reader read in it only counts as changed when `look` gives
/// something else.
pub(crate) fn select<P: PartialEq + Clone + 'static>(look: impl Fn() -> P + 'static) -> P {
    let (part, reads) = note_reads(&look);
    if reads.is_empty() {
        return part;
    }
    let before = part.clone();
    let changed: Rc<dyn Fn() -> bool> = Rc::new(move || untracked(&look) != before);
    READERS.with_borrow_mut(|readers| {
        if let Some(Some(tracker)) = readers.last_mut() {
            let start = tracker.seen.len() - reads.len();
            for seen in &mut tracker.seen[start..] {
                seen.part_changed = Some(changed.clone());
            }
        }
    });
    part
}

fn subscribe(id: ValueId, value: &Value) {
    // It may run code of the app, which reads values itself.
    let version = refresh(value, id);
    READERS.with_borrow_mut(|readers| {
        if let Some(Some(tracker)) = readers.last_mut()
            && !tracker.just_saw(id)
        {
            value.readers.borrow_mut().insert(tracker.reader);
            tracker.seen.push(Seen {
                id,
                version,
                part_changed: None,
            });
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
    seen.iter().any(Seen::changed)
}

/// Brings a derived value up to date and returns its version. It is only calculated again if
/// something it read really changed.
fn refresh(value: &Value, id: ValueId) -> u64 {
    if let Some(derivation) = &value.derived {
        calculate(value, derivation, id);
    }
    value.version.get()
}

#[inline(never)]
fn calculate(value: &Value, derivation: &Derivation, id: ValueId) {
    let cycle = REFRESHING.with_borrow(|refreshing| refreshing.contains(&id));
    assert!(!cycle, "{CYCLE}");
    if derivation.stale.replace(false) {
        let _guard = Pushed::new(&REFRESHING, id);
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
    let pending: Vec<_> = with_runtime(|runtime| {
        let seen = |widget| Some((widget, runtime.widgets.get(&widget)?.clone()));
        pending.into_iter().filter_map(seen).collect()
    });
    // When a whole value changed, a part of it may be gone, such as the item of a row that is about
    // to be removed. Nobody looks for it then: the drawing that follows builds every widget.
    let whole = |seen: &Seen| seen.part_changed.is_none() && seen.is_old();
    let draws = pending.iter().any(|(_, seen)| seen.iter().any(whole));
    for (widget, seen) in pending {
        let old = |seen: &Seen| if draws { seen.is_old() } else { seen.changed() };
        if seen.iter().any(old) {
            with_runtime(|runtime| runtime.undrawn = true);
            cx.notify(widget);
        } else {
            resubscribe(Reader::Widget(widget), &seen);
        }
    }
}

/// Whether something changed that the screen may not show yet. An event that arrives then comes from
/// what was drawn before the change.
pub(crate) fn out_of_date() -> bool {
    with_runtime(|runtime| runtime.undrawn || !runtime.pending.is_empty())
}

/// The state of a widget and of the widgets around it. The widget holds it while it is on the
/// screen, and so does each task that the widget started, or that such a task started.
#[derive(Default)]
pub(crate) struct Scope {
    values: RefCell<Vec<ValueId>>,
    _around: Option<Rc<Scope>>,
}

impl Drop for Scope {
    fn drop(&mut self) {
        let values = self.values.get_mut();
        // The thread may be ending, and then there is nothing left to tidy up.
        let _ = RUNTIME.try_with(|runtime| {
            // Not freed yet: a child that is removed with this widget may clean up later than it,
            // and use what it got from here.
            let app = {
                let mut runtime = runtime.borrow_mut();
                let first = runtime.removed.is_empty() && !values.is_empty();
                runtime.removed.append(values);
                runtime.app.clone().filter(|_| first)
            };
            if let Some(app) = app {
                app.spawn(async |_| free_values()).detach();
            }
        });
    }
}

/// The widget whose code is running, if any.
pub(crate) fn scope() -> Option<Rc<Scope>> {
    SCOPES.with_borrow(|scopes| scopes.last().cloned())
}

/// Until the result is dropped, the code that runs belongs to the widget of `scope`.
#[must_use = "it lasts until the guard is dropped"]
pub(crate) fn enter(scope: &Rc<Scope>) -> impl Sized + use<> {
    Pushed::new(&SCOPES, scope.clone())
}

/// Runs `work` as a part of the widget whose code is running now, and keeps the state of that
/// widget until it is done.
pub(crate) fn in_scope<F: Future>(work: F) -> impl Future<Output = F::Output> {
    let scope = scope();
    async move {
        let mut work = pin!(work);
        poll_fn(|cx| {
            let _scope = scope.as_ref().map(enter);
            work.as_mut().poll(cx)
        })
        .await
    }
}

/// What one widget on the screen remembers. It is dropped when the widget is removed.
pub(crate) struct Memory {
    entity: Option<EntityId>,
    /// One entry per `use_*` call, found by where the call stands in the source code.
    slots: FastMap<Vec<Call>, Kept>,
    builds: u64,
    /// The newest version of each callback prop.
    callbacks: FastMap<&'static str, ValueId>,
    effects: Vec<Effect>,
    scope: Rc<Scope>,
}

/// Where a hook is called.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Call(Place);

impl Hash for Call {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Hashes line and column only; Eq still compares the file.
        state.write_u64(u64::from(self.0.line()) << 32 | u64::from(self.0.column()));
    }
}

/// What one `use_*` call keeps.
struct Kept {
    /// Empty until the first value is made.
    value: Option<Box<dyn Any>>,
    /// The last build that made the call.
    used: Cell<u64>,
}

impl Memory {
    /// For a widget that is placed inside the current [`scope`].
    pub(crate) fn new() -> Self {
        let scope = Scope {
            values: RefCell::default(),
            _around: scope(),
        };
        Self {
            entity: None,
            slots: FastMap::default(),
            builds: 0,
            callbacks: FastMap::default(),
            effects: Vec::new(),
            scope: Rc::new(scope),
        }
    }

    pub(crate) fn scope(&self) -> Rc<Scope> {
        self.scope.clone()
    }

    /// What the `use_*` call with this key kept, if it is not the first one.
    #[track_caller]
    fn kept(&self, key: &[Call]) -> Option<&dyn Any> {
        let kept = self.slots.get(key)?;
        if kept.used.replace(self.builds) == self.builds {
            ran_twice(key);
        }
        kept.value.as_deref()
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        for effect in &self.effects {
            let _scope = enter(&self.scope);
            effect.stop();
        }
        // The thread may be ending, and then there is nothing left to tidy up.
        let _ = RUNTIME.try_with(|runtime| {
            let entity = self.entity;
            let seen = entity.and_then(|id| runtime.borrow_mut().widgets.remove(&id));
            if let (Some(entity), Some(seen)) = (entity, seen) {
                unsubscribe(Reader::Widget(entity), &seen);
            }
        });
    }
}

/// Builds a widget: what `build` reads and the `use_*` calls in it belong to this widget.
pub(crate) fn build_widget<R>(
    memory: &Rc<RefCell<Memory>>,
    entity: EntityId,
    build: impl FnOnce() -> R,
) -> R {
    {
        let mut memory = memory.borrow_mut();
        memory.builds += 1;
        memory.entity = Some(entity);
    }
    let _guard = Pushed::new(&BUILDING, memory.clone());
    let result = track_view(entity, build);
    for effect in &memory.borrow().effects {
        effect.stop_if_unused();
    }
    result
}

fn memory() -> Rc<RefCell<Memory>> {
    BUILDING
        .with(|building| building.borrow().last().cloned())
        .expect(
            "use_* functions only work while a widget is being built, not in an event or a task. A \
             function that calls them must be a widget: add #[widget] above it",
        )
}

#[cold]
#[track_caller]
fn ran_twice(key: &[Call]) -> ! {
    let place = key
        .last()
        .map(|call| call.0)
        .expect("a key ends with the call");
    panic!(
        "the use_* call at {place} ran twice in one widget, so its two states cannot be told \
         apart. If it is in a function you use more than once, add #[widget] above that \
         function. If it is in a loop, make each item its own #[widget]. If the function only \
         helps with state, add #[hook] above it"
    )
}

/// Everything until the scope is dropped belongs to the hook called at `place`.
#[doc(hidden)]
#[must_use = "the scope lasts until it is dropped"]
pub fn hook_scope(place: Place) -> impl Sized {
    Pushed::new(&HOOKS, Call(place))
}

/// What the `use_*` call at `place` keeps between builds, made by `init` the first time.
#[track_caller]
pub(crate) fn slot<V: Clone + 'static>(place: Place, init: impl FnOnce() -> V) -> V {
    let memory = memory();
    let place = Call(place);
    // Outside a `#[hook]` the place alone is the key, and looking it up allocates nothing.
    let in_hooks = HOOKS
        .with_borrow(|hooks| (!hooks.is_empty()).then(|| [hooks.as_slice(), &[place]].concat()));
    let key = in_hooks.as_deref().unwrap_or(std::slice::from_ref(&place));
    if let Some(value) = memory.borrow().kept(key) {
        return downcast::<V>(value).clone();
    }
    first_value(&memory, key, init)
}

#[cold]
fn first_value<V: Clone + 'static>(
    memory: &RefCell<Memory>,
    key: &[Call],
    init: impl FnOnce() -> V,
) -> V {
    // Noted before `init` runs, so that a call to the same place from inside it is found.
    let kept = Kept {
        value: None,
        used: Cell::new(memory.borrow().builds),
    };
    memory.borrow_mut().slots.insert(key.to_vec(), kept);
    let value = init();
    let stored: Box<dyn Any> = Box::new(value.clone());
    if let Some(kept) = memory.borrow_mut().slots.get_mut(key) {
        kept.value = Some(stored);
    }
    value
}

/// Frees the value when the current widget is removed.
pub(crate) fn owned(id: ValueId) -> ValueId {
    memory().borrow().scope.values.borrow_mut().push(id);
    id
}

/// Stops the effect when the current widget is removed or built without it.
pub(crate) fn owned_effect(effect: Effect) -> Effect {
    memory().borrow_mut().effects.push(effect.clone());
    effect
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
            let value = expect_value(id);
            let mut data = value.data.borrow_mut();
            let kept = data.downcast_mut().expect("a value keeps its type");
            let old: Callback<A> = std::mem::replace(kept, callback);
            drop(data);
            // Outside the borrow, because dropping it can run code of the app.
            drop(old);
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

/// Until [`end_task`], the values of widgets that are removed are kept.
pub(crate) fn start_task() -> TaskId {
    with_runtime(|runtime| {
        runtime.last_task += 1;
        runtime.running_tasks.insert(runtime.last_task);
        runtime.last_task
    })
}

pub(crate) fn end_task(task: TaskId) {
    let _ = RUNTIME.try_with(|runtime| runtime.borrow_mut().running_tasks.remove(&task));
    free_values();
}

/// Frees the values of scopes that ended, except those that a running task may have got from
/// elsewhere, such as an atom. Those are the values of scopes that ended after the task started.
fn free_values() {
    // The thread may be ending, and then there is nothing left to free.
    let _ = RUNTIME.try_with(|runtime| {
        let mut freed = Vec::new();
        {
            let mut runtime = runtime.borrow_mut();
            let Runtime {
                values,
                last_task,
                running_tasks,
                removed,
                retained,
                ..
            } = &mut *runtime;
            retained.extend(removed.drain(..).map(|id| (*last_task, id)));
            let oldest = running_tasks.first().copied().unwrap_or(TaskId::MAX);
            retained.retain(|(last_task, id)| {
                let used = oldest <= *last_task;
                if !used {
                    freed.extend(values.remove(id));
                }
                used
            });
        }
        // Outside the borrow, because dropping a value can run code of the app.
        drop(freed);
    });
}

/// How many values of removed widgets are still kept for running tasks.
#[cfg(feature = "testing")]
pub(crate) fn retained_values() -> usize {
    with_runtime(|runtime| runtime.retained.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Atom, Write, atom};

    static PROGRESS: Atom<u32> = atom(|| 0);

    // In here because `testing` does not claim the thread, and a test cannot open a real window.
    // Bug: an atom set from another thread changed a copy, and the screen stayed the same.
    #[test]
    fn an_atom_used_in_another_thread_names_the_fix() {
        let _claim = claim_thread();
        let result = thread::spawn(|| PROGRESS.set(50)).join();
        let message = result.expect_err("it stops");
        assert_eq!(message.downcast_ref::<String>().unwrap(), OTHER_THREAD);
    }
}
