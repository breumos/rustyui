//! `use_*` functions, which give a widget state and work outside drawing.

use crate::{
    Read, State, Write,
    runtime::{self, EffectCleanups},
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

/// Remembers the result of `calculate` until `input` changes.
///
/// `calculate` cannot capture variables, so a forgotten input does not compile.
#[track_caller]
pub fn use_memo<D, T>(input: D, calculate: fn(&D) -> T) -> T
where
    D: PartialEq + 'static,
    T: Clone + 'static,
{
    let memo = runtime::slot(Location::caller(), || Rc::new(RefCell::new(None::<(D, T)>)));
    let known = match &*memo.borrow() {
        Some((old, result)) if *old == input => Some(result.clone()),
        _ => None,
    };
    known.unwrap_or_else(|| {
        let result = runtime::untracked(|| calculate(&input));
        memo.replace(Some((input, result.clone())));
        result
    })
}

/// Runs `effect` after drawing, the first time and each time `input` changes.
///
/// `effect` cannot capture variables, so a forgotten input does not compile. Undo its work with
/// [`on_cleanup`].
#[track_caller]
pub fn use_effect<D>(input: D, effect: fn(D))
where
    D: PartialEq + Clone + 'static,
{
    let (last_input, cleanups) = runtime::slot(Location::caller(), || {
        let last_input = Rc::new(RefCell::new(None::<D>));
        (last_input, EffectCleanups::for_widget())
    });
    if last_input.borrow().as_ref() == Some(&input) {
        return;
    }
    last_input.replace(Some(input.clone()));
    runtime::spawn(async move { cleanups.run(|| effect(input)) });
}

/// Inside [`use_effect`]: runs `cleanup` before the effect runs again, and when the widget is
/// removed.
#[track_caller]
pub fn on_cleanup(cleanup: impl FnOnce() + 'static) {
    runtime::add_cleanup(Box::new(cleanup));
}

/// Something that is loaded, made with [`use_resource`].
#[derive(Clone, PartialEq, Debug)]
pub enum Resource<T> {
    Loading,
    Ready(T),
    /// Loading failed, with a message for the user.
    Failed(String),
}

/// Loads something, and loads it again when `input` changes. An older load that is still running
/// is dropped.
///
/// `load` cannot capture variables, so a forgotten input does not compile.
#[track_caller]
pub fn use_resource<D, T, E, F>(input: D, load: fn(D) -> F) -> Resource<T>
where
    D: PartialEq + Clone + 'static,
    T: Clone + 'static,
    E: Display + 'static,
    F: Future<Output = Result<T, E>> + 'static,
{
    type Running<D> = Rc<RefCell<Option<(D, Task<()>)>>>;

    let (resource, running) = runtime::slot(Location::caller(), || {
        let resource = owned_state(Resource::<T>::Loading);
        (resource, Running::<D>::default())
    });
    let current = resource.get();
    let up_to_date = matches!(&*running.borrow(), Some((old, _)) if *old == input);
    if up_to_date {
        return current;
    }

    let request = input.clone();
    let task = runtime::app().spawn(async move |_| {
        // The old result must not come back if the widget is drawn before the new one is in.
        if resource.with(|resource| !matches!(resource, Resource::Loading)) {
            resource.update(|resource| *resource = Resource::Loading);
        }
        let result = match load(request).await {
            Ok(value) => Resource::Ready(value),
            Err(error) => Resource::Failed(error.to_string()),
        };
        resource.update(|resource| *resource = result);
    });
    running.replace(Some((input, task)));
    Resource::Loading
}

/// Runs async work from an event. Setting state in it is safe even after the widget is gone.
pub fn spawn(work: impl Future<Output = ()> + 'static) {
    runtime::spawn(work);
}

/// Waits inside async work: `sleep(Duration::from_secs(1)).await`.
pub fn sleep(duration: Duration) -> impl Future<Output = ()> {
    runtime::app().background_executor().timer(duration)
}
