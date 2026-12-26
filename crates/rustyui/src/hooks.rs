//! `use_*` functions, which give a widget state and work outside drawing.

use crate::{
    Read, State, Write,
    effects::{self, Effect},
    runtime::{self, Seen},
};
use gpui::Task;
use std::{cell::RefCell, fmt::Display, panic::Location, rc::Rc, time::Duration};

/// State that belongs to this widget and lasts as long as it is on the screen.
#[track_caller]
pub fn use_state<T>(first: T) -> State<T> {
    use_state_with(|| first)
}

/// Like [`use_state`], for a first value that is slow to make. `first` runs once.
#[track_caller]
pub fn use_state_with<T>(first: impl FnOnce() -> T) -> State<T> {
    runtime::slot(Location::caller(), || owned_state(first()))
}

/// State that is freed with the current widget.
fn owned_state<T>(first: T) -> State<T> {
    State::from_id(runtime::owned(runtime::add_plain(first)))
}

/// Remembers the result of `calculate` until `input` changes, or an atom or state that it read.
///
/// `calculate` cannot capture variables, so a forgotten input does not compile.
#[track_caller]
pub fn use_memo<D, T>(input: D, calculate: fn(&D) -> T) -> T
where
    D: PartialEq + 'static,
    T: Clone + 'static,
{
    struct Known<D, T> {
        input: D,
        reads: Vec<Seen>,
        result: T,
    }

    let memo = runtime::slot(Location::caller(), || {
        Rc::new(RefCell::new(None::<Known<D, T>>))
    });
    if let Some(known) = &*memo.borrow()
        && known.input == input
        && runtime::still_the_same(&known.reads)
    {
        return known.result.clone();
    }
    let (result, reads) = runtime::note_reads(|| calculate(&input));
    memo.replace(Some(Known {
        input,
        reads,
        result: result.clone(),
    }));
    result
}

/// Runs `effect` after drawing, the first time and each time `input` changes.
///
/// `effect` cannot capture variables, so a forgotten input does not compile. An atom or state that
/// it reads does not make it run again. Pass the value as `input` for that. Undo its work with
/// [`on_cleanup`].
///
/// In an `if`, the effect is cleaned up when the `if` turns false, and runs again when it turns true.
#[track_caller]
pub fn use_effect<D>(input: D, effect: fn(D))
where
    D: PartialEq + Clone + 'static,
{
    let (last_input, this) = runtime::slot(Location::caller(), || {
        let last_input = Rc::new(RefCell::new(None::<D>));
        (last_input, runtime::owned_effect(Effect::default()))
    });
    if this.keep() && last_input.borrow().as_ref() == Some(&input) {
        return;
    }
    last_input.replace(Some(input.clone()));
    this.start(move || effect(input));
}

/// Inside [`use_effect`]: runs `cleanup` before the effect runs again, when the widget is removed,
/// and when the widget is drawn without the effect.
#[track_caller]
pub fn on_cleanup(cleanup: impl FnOnce() + 'static) {
    effects::add_cleanup(Box::new(cleanup));
}

/// Something that is loaded, made with [`use_resource`].
#[derive(Clone, PartialEq, Debug)]
pub enum Resource<T> {
    /// Not there yet.
    Loading,
    /// Loaded, with what was loaded.
    Ready(T),
    /// Loading failed, with a message for the user.
    Failed(String),
}

/// Loads something, and loads it again when `input` changes. An older load that is still running
/// is dropped.
///
/// `load` cannot capture variables, so a forgotten input does not compile. An atom or state that it
/// reads does not make it load again. Pass the value as `input` for that.
#[track_caller]
pub fn use_resource<D, T, E, F>(input: D, load: fn(D) -> F) -> Resource<T>
where
    D: PartialEq + Clone + 'static,
    T: Clone + 'static,
    E: Display + 'static,
    F: Future<Output = Result<T, E>> + 'static,
{
    struct Load<D> {
        input: D,
        number: u32,
        _task: Task<()>,
    }

    let (last_result, last_load) = runtime::slot(Location::caller(), || {
        // With the number of its load, so that an old result is never shown for a new input.
        let last_result = owned_state((0, Resource::<T>::Loading));
        (last_result, Rc::new(RefCell::new(None::<Load<D>>)))
    });
    let (loaded, result) = last_result.get();
    let mut last_load = last_load.borrow_mut();
    let number = match &*last_load {
        Some(load) if load.input == input && load.number == loaded => return result,
        Some(load) if load.input == input => return Resource::Loading,
        Some(load) => load.number + 1,
        None => 1,
    };

    let request = input.clone();
    let work = runtime::in_scope(async move {
        let result = match load(request).await {
            Ok(value) => Resource::Ready(value),
            Err(error) => Resource::Failed(error.to_string()),
        };
        last_result.update(|last| *last = (number, result));
    });
    let task = runtime::app().spawn(async move |_| work.await);
    *last_load = Some(Load {
        input,
        number,
        _task: task,
    });
    Resource::Loading
}

/// Runs async work from an event. Setting state in it is safe even after the widget is gone.
///
/// For that, a task keeps the state of the widget it was started from and of the widgets around it,
/// and so does every task that it starts. It also keeps the state of any other widget that is
/// removed while it runs, which it may have got from an atom. A task that never ends would keep all
/// of that forever, so repeat something with a new task each time:
///
/// ```
/// # use rustyui::prelude::*;
/// # use std::time::Duration;
/// static SECONDS: Atom<u32> = atom(|| 0);
///
/// fn tick() {
///     spawn(async {
///         sleep(Duration::from_secs(1)).await;
///         SECONDS.update(|n| *n += 1);
///         tick();
///     });
/// }
/// ```
///
/// Atoms and state only work on the thread of the app. Do slow work in another thread, and wait for
/// its result here:
///
/// ```
/// # use rustyui::prelude::*;
/// # use std::time::Duration;
/// # static TOTAL: Atom<u64> = atom(|| 0);
/// # fn add_up() -> u64 { 1 }
/// # fn start() {
/// let work = std::thread::spawn(add_up);
/// spawn(async move {
///     while !work.is_finished() {
///         sleep(Duration::from_millis(50)).await;
///     }
///     if let Ok(total) = work.join() {
///         TOTAL.set(total);
///     }
/// });
/// # }
/// ```
pub fn spawn(work: impl Future<Output = ()> + 'static) {
    effects::spawn(work);
}

/// Waits inside async work: `sleep(Duration::from_secs(1)).await`.
pub fn sleep(duration: Duration) -> impl Future<Output = ()> {
    runtime::app().background_executor().timer(duration)
}
