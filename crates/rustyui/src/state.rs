//! Values that widgets read and events change.

use crate::runtime::{self, Scope, ValueId};
use std::{
    fmt,
    marker::PhantomData,
    rc::{Rc, Weak},
    sync::atomic::{AtomicBool, Ordering},
};

/// A value that belongs to a widget, made with [`use_state`](crate::use_state).
///
/// It is a small handle: copy it into event handlers, or pass it to a child as a prop. It cannot go
/// to another thread. [`spawn`](crate::spawn) shows how to bring a result back from one.
///
/// ```compile_fail,E0277
/// # use rustyui::prelude::*;
/// # fn page() {
/// let count = use_state(0);
/// std::thread::spawn(move || count.set(1));
/// # }
/// ```
pub struct State<T: 'static> {
    id: ValueId,
    /// A pointer, because values live on one thread and this makes the handle stay there too.
    kind: PhantomData<*const T>,
}

impl<T> State<T> {
    pub(crate) fn from_id(id: ValueId) -> Self {
        Self {
            id,
            kind: PhantomData,
        }
    }

    pub(crate) fn id(&self) -> ValueId {
        self.id
    }
}

impl<T> Clone for State<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for State<T> {}

impl<T> PartialEq for State<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl State<bool> {
    /// Turns `true` into `false` and back.
    #[track_caller]
    pub fn toggle(&self) {
        self.update(|on| *on = !*on);
    }
}

/// Keeps atoms and derived values out of a `const`, where each use would be a value of its own.
///
/// Rust turns `&CONST` into a `&'static` of a fresh copy for each use. A type with interior
/// mutability is not promoted, so `&CONST` ends before `get` or `set` can take it, and they do not
/// compile. Text only borrows for a moment, which does compile: that copy is dropped right after,
/// and a `static` never is, so the drop of a used value stops with a message.
struct NotConst {
    used: AtomicBool,
}

impl NotConst {
    const fn new() -> Self {
        Self {
            used: AtomicBool::new(false),
        }
    }

    /// The address of this value, which stands for it for as long as the app runs.
    fn address_of<T>(&self, value: &T) -> usize {
        self.used.store(true, Ordering::Relaxed);
        std::ptr::from_ref(value).addr()
    }
}

impl Drop for NotConst {
    fn drop(&mut self) {
        // A second panic while the first one unwinds would abort.
        assert!(
            std::thread::panicking() || !*self.used.get_mut(),
            "an atom or derived value was used and then dropped, so it is not one value: declare \
             it with `static`, not with `const` or `let`"
        );
    }
}

/// A value for the whole app, declared as a `static` with [`atom`].
///
/// A `const` does not work, because each use of a `const` would be a value of its own. Showing one
/// in text stops with a message, and `get` or `set` on one does not compile:
///
/// ```compile_fail,E0716
/// use rustyui::prelude::*;
///
/// const COUNT: Atom<i32> = atom(|| 0);
///
/// fn press() {
///     COUNT.update(|count| *count += 1);
/// }
/// ```
pub struct Atom<T: 'static> {
    first: fn() -> T,
    not_const: NotConst,
}

/// Declares a value for the whole app: `static CART: Atom<Vec<Item>> = atom(|| vec![]);`.
///
/// It can be set before the app runs, and then the app starts with that value. Use from another
/// thread than the app's stops with a message.
pub const fn atom<T>(first: fn() -> T) -> Atom<T> {
    Atom {
        first,
        not_const: NotConst::new(),
    }
}

impl<T> Atom<T> {
    #[track_caller]
    fn id(&self) -> ValueId {
        runtime::global(self.not_const.address_of(self), || {
            runtime::add_plain(runtime::untracked(self.first))
        })
    }
}

/// A value calculated from atoms, declared as a `static` with [`derived`].
///
/// A `const` does not work here either:
///
/// ```compile_fail,E0716
/// use rustyui::prelude::*;
///
/// static PRICE: Atom<i32> = atom(|| 10);
/// const DOUBLE: Derived<i32> = derived(|| PRICE.get() * 2);
///
/// fn show() -> i32 {
///     DOUBLE.get()
/// }
/// ```
pub struct Derived<T: 'static> {
    calculate: fn() -> T,
    not_const: NotConst,
}

/// Declares a value that follows the atoms it reads. It cannot be set.
pub const fn derived<T>(calculate: fn() -> T) -> Derived<T> {
    Derived {
        calculate,
        not_const: NotConst::new(),
    }
}

impl<T: PartialEq> Derived<T> {
    #[track_caller]
    fn peek<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        let id = runtime::global(self.not_const.address_of(self), || {
            runtime::add_derived(self.calculate)
        });
        runtime::read(id, |value: &Option<T>| {
            f(value
                .as_ref()
                .expect("a derived value is calculated before it is read"))
        })
    }
}

/// Reading a value. A widget that reads one is drawn again when it changes.
pub trait Read<T: 'static>: Copy {
    /// Looks at the value without copying it.
    fn with<R>(self, f: impl FnOnce(&T) -> R) -> R;

    /// A copy of the value.
    #[track_caller]
    fn get(self) -> T
    where
        T: Clone,
    {
        self.with(T::clone)
    }

    /// A part of the value, or something worked out from it. A widget that reads only this is drawn
    /// again when `part` gives something else, and not at each change of the value:
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// #[derive(Clone, PartialEq)]
    /// struct User { name: String, age: u32 }
    ///
    /// static USER: Atom<User> = atom(|| User { name: "Ada".into(), age: 36 });
    ///
    /// #[widget]
    /// fn greeting() -> impl View {
    ///     let name = USER.select(|user| user.name.clone());
    ///     text(f!("Hello {name}"))
    /// }
    /// ```
    ///
    /// `part` also runs after a change, before the screen is drawn. An item may be gone by then, so
    /// look for it with `get(index)` and not with `[index]`.
    #[track_caller]
    fn select<P: PartialEq + Clone + 'static>(self, part: impl Fn(&T) -> P + 'static) -> P
    where
        Self: 'static,
    {
        runtime::select(move || self.with(&part))
    }
}

/// Changing a value, from an event or an effect.
pub trait Write<T: 'static>: Read<T> + 'static {
    /// Changes the value in place.
    fn update(self, f: impl FnOnce(&mut T));

    #[doc(hidden)]
    fn read_part<R>(self, f: impl FnOnce(&mut T) -> R) -> R;

    /// Replaces the value. Nothing is drawn again if it is the same as before.
    #[track_caller]
    fn set(self, value: T)
    where
        T: PartialEq,
    {
        if runtime::untracked(|| self.with(|old| *old != value)) {
            self.update(|old| *old = value);
        }
    }

    /// A two-way link to one part of the value, for an input:
    /// `text_field("Name", form.bind(|form| &mut form.name))`.
    fn bind<U: Clone + 'static>(self, part: impl Fn(&mut T) -> &mut U + 'static) -> Bind<U> {
        let part = Rc::new(part);
        let read = part.clone();
        Bind {
            get: Rc::new(move || self.read_part(|value| read(value).clone())),
            set: Rc::new(move |new| self.update(|value| *part(value) = new)),
        }
    }
}

impl<T> Read<T> for State<T> {
    #[track_caller]
    fn with<R>(self, f: impl FnOnce(&T) -> R) -> R {
        runtime::read(self.id, f)
    }
}

impl<T> Write<T> for State<T> {
    #[track_caller]
    fn update(self, f: impl FnOnce(&mut T)) {
        runtime::write(self.id, f);
    }

    fn read_part<R>(self, f: impl FnOnce(&mut T) -> R) -> R {
        runtime::read_part(self.id, f)
    }
}

impl<T> Read<T> for &'static Atom<T> {
    #[track_caller]
    fn with<R>(self, f: impl FnOnce(&T) -> R) -> R {
        runtime::read(self.id(), f)
    }
}

impl<T> Write<T> for &'static Atom<T> {
    #[track_caller]
    fn update(self, f: impl FnOnce(&mut T)) {
        runtime::write(self.id(), f);
    }

    fn read_part<R>(self, f: impl FnOnce(&mut T) -> R) -> R {
        runtime::read_part(self.id(), f)
    }
}

impl<T: PartialEq> Read<T> for &'static Derived<T> {
    #[track_caller]
    fn with<R>(self, f: impl FnOnce(&T) -> R) -> R {
        self.peek(f)
    }
}

// Text shows a value as it is, so `f!("{count}")` needs no `.get()`.

impl<T: fmt::Display> fmt::Display for State<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.with(|value| value.fmt(formatter))
    }
}

impl<T: fmt::Display> fmt::Display for Atom<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        runtime::read(self.id(), |value: &T| value.fmt(formatter))
    }
}

impl<T: fmt::Display + PartialEq> fmt::Display for Derived<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.peek(|value| value.fmt(formatter))
    }
}

/// What an input reads and changes: a whole [`State`], an [`Atom`] or one field of either.
pub struct Bind<T> {
    get: Rc<dyn Fn() -> T>,
    set: Rc<dyn Fn(T)>,
}

impl<T> Bind<T> {
    /// A copy of the value.
    pub fn get(&self) -> T {
        (self.get)()
    }

    /// Replaces the value.
    pub fn set(&self, value: T) {
        (self.set)(value);
    }
}

impl<T> Clone for Bind<T> {
    fn clone(&self) -> Self {
        Self {
            get: self.get.clone(),
            set: self.set.clone(),
        }
    }
}

/// Unlike `bind(|value| value)`, it can be read while something else reads the value.
fn whole<T: Clone + 'static>(value: impl Write<T>) -> Bind<T> {
    Bind {
        get: Rc::new(move || value.get()),
        set: Rc::new(move |new| value.update(|old| *old = new)),
    }
}

impl<T: Clone> From<State<T>> for Bind<T> {
    fn from(state: State<T>) -> Self {
        whole(state)
    }
}

impl<T: Clone> From<&'static Atom<T>> for Bind<T> {
    fn from(atom: &'static Atom<T>) -> Self {
        whole(atom)
    }
}

/// An event prop. `Callback<T>` carries a value, and a plain `Callback` carries none.
///
/// Inside a `#[widget]` it is an ordinary function: `on_change(5)`.
pub struct Callback<T = ()> {
    /// Nothing for the default, which is made for every button and does nothing.
    run: Option<Rc<dyn Fn(T)>>,
    /// The widget that made it. A task that `run` starts keeps the state of that widget. Not held
    /// from here, because a widget can keep a callback in its own state.
    scope: Weak<Scope>,
}

impl<T> Callback<T> {
    /// Runs `f` with the value on each call.
    pub fn new(f: impl Fn(T) + 'static) -> Self {
        Self {
            run: Some(Rc::new(f)),
            scope: runtime::scope().map_or_else(Weak::new, |scope| Rc::downgrade(&scope)),
        }
    }

    /// Passes `value` to the function.
    pub fn call(&self, value: T) {
        if let Some(run) = &self.run {
            let scope = self.scope.upgrade();
            let _scope = scope.as_ref().map(runtime::enter);
            run(value);
        }
    }
}

impl<T> Clone for Callback<T> {
    fn clone(&self) -> Self {
        Self {
            run: self.run.clone(),
            scope: self.scope.clone(),
        }
    }
}

/// Does nothing.
impl<T> Default for Callback<T> {
    fn default() -> Self {
        Self {
            run: None,
            scope: Weak::new(),
        }
    }
}
