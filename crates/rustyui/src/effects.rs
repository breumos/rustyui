//! Work outside drawing: effects with their clean-up, and tasks.

use crate::runtime::{self, TaskId};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

thread_local! {
    /// Collects `on_cleanup` calls while an effect runs.
    static CLEANUPS: RefCell<Option<Vec<Cleanup>>> = const { RefCell::new(None) };
}

type Cleanup = Box<dyn FnOnce()>;

/// One effect of a widget. It is stopped when the widget is removed or built without it.
#[derive(Clone, Default)]
pub(crate) struct Effect(Rc<EffectState>);

#[derive(Default)]
struct EffectState {
    cleanups: RefCell<Vec<Cleanup>>,
    /// Whether the build that is going on has come across it.
    used: Cell<bool>,
    /// Whether the effect has run, or is about to, and was not stopped since.
    active: Cell<bool>,
}

impl Effect {
    /// Notes that this build uses the effect. Returns whether it is still active.
    pub(crate) fn keep(&self) -> bool {
        self.0.used.set(true);
        self.0.active.get()
    }

    /// Runs `effect` after drawing, and before that the clean-up of the previous run.
    pub(crate) fn start(&self, effect: impl FnOnce() + 'static) {
        self.0.active.set(true);
        let this = self.clone();
        spawn(async move {
            if this.0.active.get() {
                this.clean_up();
                CLEANUPS.set(Some(Vec::new()));
                effect();
                this.0.cleanups.replace(CLEANUPS.take().unwrap_or_default());
            }
        });
    }

    pub(crate) fn stop(&self) {
        self.0.active.set(false);
        self.clean_up();
    }

    /// Stops the effect after drawing if this build did not use it.
    pub(crate) fn stop_if_unused(&self) {
        if !self.0.used.take() && self.0.active.replace(false) {
            let this = self.clone();
            spawn(async move {
                if !this.0.active.get() {
                    this.clean_up();
                }
            });
        }
    }

    fn clean_up(&self) {
        let cleanups = self.0.cleanups.take();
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

/// Keeps the values of widgets that are removed while a task runs.
struct TaskGuard(TaskId);

impl TaskGuard {
    fn new() -> Self {
        Self(runtime::start_task())
    }
}

impl Drop for TaskGuard {
    fn drop(&mut self) {
        runtime::end_task(self.0);
    }
}

/// Runs a future on the main thread. State stays usable in it, and in the tasks that it starts,
/// even if its widget is removed.
pub(crate) fn spawn(future: impl Future<Output = ()> + 'static) {
    let guard = TaskGuard::new();
    let work = runtime::in_scope(async move {
        let _guard = guard;
        future.await;
    });
    runtime::app().spawn(async move |_| work.await).detach();
}
