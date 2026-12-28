//! A week planner: projects on the left, the tasks of a day in the middle, the open task on the
//! right. Run it with `cargo run --example planner`.

use rustyui::{Text, prelude::*};

const PROJECTS: [&str; 4] = [
    "Boathouse refit",
    "Rooftop garden",
    "Winter market",
    "Studio website",
];

const DAYS: [(&str, &str); 5] = [
    ("Monday", "12 October"),
    ("Tuesday", "13 October"),
    ("Wednesday", "14 October"),
    ("Thursday", "15 October"),
    ("Friday", "16 October"),
];

/// The day that the planner opens on.
const TODAY: usize = 1;

const HALF_HOURS_IN_A_DAY: u32 = 16;

#[derive(Clone, PartialEq)]
struct Task {
    id: u32,
    title: String,
    project: &'static str,
    /// An index into [`DAYS`].
    day: usize,
    minutes: u32,
    started: bool,
    done: bool,
    steps: Vec<Step>,
    notes: String,
}

#[derive(Clone, PartialEq)]
struct Step {
    title: String,
    done: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Group {
    InProgress,
    ToDo,
    Done,
}

impl Task {
    fn group(&self) -> Group {
        if self.done {
            Group::Done
        } else if self.started {
            Group::InProgress
        } else {
            Group::ToDo
        }
    }
}

static TASKS: Atom<Vec<Task>> = atom(sample_tasks);
static DAY: Atom<usize> = atom(|| TODAY);
/// The project whose tasks show. `None` shows all of them.
static PROJECT: Atom<Option<&'static str>> = atom(|| None);
static SEARCH: Atom<String> = atom(String::new);
static OPEN_TASK: Atom<Option<u32>> = atom(|| Some(1));
static ADDING: Atom<bool> = atom(|| false);

/// The tasks of the chosen project, on any day.
static IN_PROJECT: Derived<Vec<Task>> = derived(|| {
    let project = PROJECT.get();
    let mut tasks = TASKS.get();
    tasks.retain(|task| project.is_none_or(|project| task.project == project));
    tasks
});

/// The tasks in the middle of the window.
static SHOWN: Derived<Vec<Task>> = derived(|| {
    let (day, search) = (DAY.get(), SEARCH.get().trim().to_lowercase());
    let mut tasks = IN_PROJECT.get();
    tasks.retain(|task| task.day == day && task.title.to_lowercase().contains(&search));
    tasks
});

fn task_mut(tasks: &mut [Task], id: u32) -> &mut Task {
    let task = tasks.iter_mut().find(|task| task.id == id);
    task.expect("a task is removed together with what shows it")
}

/// Connects an input to a part of one task.
fn part_of<T: Clone + 'static>(id: u32, part: impl Fn(&mut Task) -> &mut T + 'static) -> Bind<T> {
    TASKS.bind(move |tasks| part(task_mut(tasks, id)))
}

// ---------------------------------------------------------------------------------------- Colours

const LIGHT: Theme = Theme {
    background: Color::new(0xffffff),
    surface: Color::new(0xf3f5f4),
    surface_hover: Color::new(0xe7ebe9),
    text: Color::new(0x15201b),
    muted_text: Color::new(0x5c6963),
    border: Color::new(0xe1e6e3),
    primary: Color::new(0x15201b),
    on_primary: Color::new(0xffffff),
    focus: Color::new(0x0b7a53),
    radius: 7.,
    ..Theme::light()
};

const DARK: Theme = Theme {
    background: Color::new(0x121715),
    surface: Color::new(0x1a211e),
    surface_hover: Color::new(0x232c28),
    text: Color::new(0xe9efec),
    muted_text: Color::new(0x9aa8a1),
    border: Color::new(0x2b3531),
    primary: Color::new(0xe9efec),
    on_primary: Color::new(0x121715),
    focus: Color::new(0x4fd1a0),
    radius: 7.,
    ..Theme::dark()
};

/// The one strong colour of the app, for what is chosen, planned and done.
#[derive(Clone, Copy, PartialEq)]
struct Accent {
    strong: Color,
    soft: Color,
    /// Behind text.
    tint: Color,
}

static ACCENT: Derived<Accent> = derived(|| {
    if THEME.get() == DARK {
        Accent {
            strong: Color::new(0x4fd1a0),
            soft: Color::new(0x2a5f4c),
            tint: Color::new(0x18302a),
        }
    } else {
        Accent {
            strong: Color::new(0x0b7a53),
            soft: Color::new(0xa5d6c1),
            tint: Color::new(0xdff0e8),
        }
    }
});

// ---------------------------------------------------------------------------------------- Window

fn planner() -> impl View {
    row((
        sidebar(),
        day_page(),
        // By its key, each task has a panel of its own.
        each(open_task(), |task| task.id, task_panel),
        new_task_dialog(),
    ))
    .grow()
}

fn open_task() -> Option<Task> {
    let id = OPEN_TASK.get();
    TASKS.with(|tasks| tasks.iter().find(|task| Some(task.id) == id).cloned())
}

/// Small text that is less important than what is around it.
fn caption(words: impl Into<String>) -> Text {
    text(words.into()).size(12).color(THEME.get().muted_text)
}

/// The time that tasks take, either all of them or only those that are done.
fn minutes<'a>(tasks: impl IntoIterator<Item = &'a Task>, only_done: bool) -> u32 {
    let tasks = tasks.into_iter().filter(|task| task.done || !only_done);
    tasks.map(|task| task.minutes).sum()
}

fn duration(minutes: u32) -> String {
    if minutes > 0 && minutes < 60 {
        f!("{minutes} min")
    } else {
        f!("{f64::from(minutes) / 60.0} h")
    }
}

// --------------------------------------------------------------------------------------- Sidebar

#[widget]
fn sidebar() -> impl View {
    let dark = use_state(false);
    use_effect(dark.get(), |dark| {
        THEME.set(if dark { DARK } else { LIGHT })
    });
    let theme = THEME.get();

    column((
        row((logo(), heading1("Planner").size(16)))
            .gap(10)
            .padding_x(8)
            .height(40)
            .center(),
        column((
            project_link("All projects", None),
            each(
                PROJECTS,
                |name| *name,
                |name| project_link(name, Some(name)),
            ),
        ))
        .gap(4),
        spacer(),
        week_total(),
        divider(),
        column(switch("Dark mode", dark)).padding_x(8),
    ))
    .gap(24)
    .padding_x(12)
    .padding_y(24)
    .width(216)
    .background(theme.surface)
    .border_right(1, theme.border)
}

/// Three hours of a day.
fn logo() -> impl View {
    let accent = ACCENT.get();
    let bar = |height, color| {
        column(())
            .width(4)
            .height(height)
            .radius(2)
            .background(color)
    };
    row((
        bar(10, accent.soft),
        bar(18, accent.strong),
        bar(14, accent.strong),
    ))
    .gap(2)
    .center()
}

fn week_total() -> impl View {
    let (planned, done) = IN_PROJECT.with(|tasks| (minutes(tasks, false), minutes(tasks, true)));
    column((
        caption("Planned this week"),
        text(duration(planned)).size(24).bold(),
        caption(f!("{duration(done)} done")),
    ))
    .gap(4)
    .padding_x(8)
}

fn project_link(name: &'static str, project: Option<&'static str>) -> impl View {
    let (theme, tint) = (THEME.get(), ACCENT.get().tint);
    let chosen = PROJECT.get() == project;
    let left = TASKS.with(|tasks| {
        let open = tasks.iter().filter(|task| !task.done);
        open.filter(|task| project.is_none_or(|project| task.project == project))
            .count()
    });

    let content = row((
        text(name)
            .max_lines(1)
            .style_if(chosen, |it| it.weight(600)),
        caption(left.to_string()),
    ))
    .justify(Justify::Between)
    .align(Align::Center)
    .gap(8);

    pressable(f!("{name}, {left} to do"), content)
        .on_press(move || PROJECT.set(project))
        .padding(8)
        .style_if(chosen, |it| it.background(tint))
        .hover(move |it| it.background(if chosen { tint } else { theme.surface_hover }))
}

// --------------------------------------------------------------------------------------- The day

fn day_page() -> impl View {
    let (day, date) = DAYS[DAY.get()];

    let title = row((
        heading2(day).size(24),
        text(date).size(24).color(THEME.get().muted_text),
    ))
    .gap(8)
    .align(Align::Center);
    let actions = row((
        text_field("Find a task", &SEARCH)
            .placeholder("Find a task")
            .hide_label()
            .width(200),
        button("New task").primary().on_press(|| ADDING.set(true)),
    ))
    .gap(8)
    .align(Align::Center);

    scroll((
        row((title, actions))
            .justify(Justify::Between)
            .align(Align::Center),
        row(each(0..DAYS.len(), |day| *day, day_card)).gap(8),
        task_group("In progress", Group::InProgress),
        task_group("To do", Group::ToDo),
        task_group("Done", Group::Done),
        when(SHOWN.with(|tasks| tasks.is_empty()), nothing_here),
    ))
    .label("Tasks of the day")
    .gap(24)
    .padding(24)
    .grow()
}

/// A day of the week, with a mark for each half hour: done, planned or free.
fn day_card(day: usize) -> impl View {
    let (theme, accent) = (THEME.get(), ACCENT.get());
    let (name, date) = DAYS[day];
    let chosen = DAY.get() == day;
    let (planned, done) = IN_PROJECT.with(|tasks| {
        let on_day = || tasks.iter().filter(|task| task.day == day);
        (minutes(on_day(), false), minutes(on_day(), true))
    });

    let marks = row(each(
        0..HALF_HOURS_IN_A_DAY,
        |n| *n,
        move |n| {
            let color = if n * 30 < done {
                accent.strong
            } else if n * 30 < planned {
                accent.soft
            } else {
                theme.border
            };
            column(()).grow().height(12).radius(1).background(color)
        },
    ))
    .gap(2);
    let content = column((
        row((text(&name[..3]).weight(600), date_mark(day)))
            .justify(Justify::Between)
            .align(Align::Center),
        marks,
        caption(duration(planned)),
    ))
    .gap(8);

    let (background, line) = if chosen {
        (accent.tint, accent.strong)
    } else {
        (theme.surface, theme.surface)
    };
    pressable(f!("{name} {date}, {duration(planned)} planned"), content)
        .on_press(move || DAY.set(day))
        .padding(11)
        .border(1, line)
        .radius(8)
        .grow()
        .background(background)
        .hover(move |it| {
            if chosen {
                it
            } else {
                it.background(theme.surface_hover).border_color(accent.soft)
            }
        })
}

/// The number of the day, which stands out for today.
fn date_mark(day: usize) -> impl View {
    let (_, date) = DAYS[day];
    let number = text(&date[..2]).size(12);
    if day == TODAY {
        number.bold().color(ACCENT.get().strong)
    } else {
        number.color(THEME.get().muted_text)
    }
}

fn task_group(title: &str, group: Group) -> Option<impl View + use<>> {
    let mut tasks = SHOWN.get();
    tasks.retain(|task| task.group() == group);

    when(!tasks.is_empty(), || {
        column((
            row((heading3(title).size(13), caption(tasks.len().to_string())))
                .gap(8)
                .align(Align::Center)
                .padding_x(8)
                .padding_y(6)
                .border_bottom(1, THEME.get().border),
            each(tasks, |task| task.id, task_row),
        ))
        .gap(2)
    })
}

/// The box ticks the task off. A press anywhere else in the row opens it.
fn task_row(task: Task) -> impl View {
    let (theme, tint) = (THEME.get(), ACCENT.get().tint);
    let id = task.id;
    let open = OPEN_TASK.get() == Some(id);

    let content = row((
        text(task.title.as_str())
            .max_lines(1)
            .grow()
            .style_if(task.done, |it| it.strikethrough().color(theme.muted_text)),
        caption(task.project).max_lines(1).width(112),
        caption(duration(task.minutes))
            .width(48)
            .text_align(Align::End),
        icon("chevron_right").size(16).color(theme.muted_text),
    ))
    .gap(16)
    .align(Align::Center);

    row((
        checkbox(task.title.as_str(), part_of(id, |task| &mut task.done)).hide_label(),
        pressable(f!("Open {task.title}"), content)
            .on_press(move || OPEN_TASK.set(Some(id)))
            .padding_x(8)
            .padding_y(11)
            .grow(),
    ))
    .gap(4)
    .align(Align::Center)
    .padding_left(8)
    .radius(8)
    .style_if(open, |it| it.background(tint))
    // The whole row shows the pointer, as the open one does.
    .hover(move |it| it.background(if open { tint } else { theme.surface_hover }))
}

fn nothing_here() -> impl View {
    let (day, _) = DAYS[DAY.get()];
    let words = if SEARCH.with(|search| search.trim().is_empty()) {
        f!("Nothing is planned for {day}.")
    } else {
        f!("No task on {day} matches \u{201c}{SEARCH}\u{201d}.")
    };
    text(words).color(THEME.get().muted_text)
}

// ---------------------------------------------------------------------------------- The open task

#[widget]
fn task_panel(task: Task) -> impl View {
    let deleting = use_state(false);
    let (id, done) = (task.id, task.done);

    let header = row((
        caption(task.project),
        icon_button("x", "Close the task")
            .small()
            .on_press(|| OPEN_TASK.set(None)),
    ))
    .justify(Justify::Between)
    .align(Align::Center);

    column((
        column((header, heading2(task.title.as_str()).size(20))).gap(4),
        switch("In progress", part_of(id, |task| &mut task.started)).disabled(done),
        select("Day", part_of(id, |task| &mut task.day), day_options()),
        select(
            "Time",
            part_of(id, |task| &mut task.minutes),
            time_options(),
        ),
        when(!task.steps.is_empty(), || steps(task)),
        text_area("Notes", part_of(id, |task| &mut task.notes)).rows(5),
        spacer(),
        row((
            button("Delete")
                .large()
                .on_press(move || deleting.set(true)),
            button(if done { "Reopen" } else { "Mark as done" })
                .primary()
                .large()
                .grow()
                .on_press(move || TASKS.update(|tasks| task_mut(tasks, id).done = !done)),
        ))
        .gap(8),
        dialog(
            deleting,
            "Delete this task?",
            (
                text("Its steps and notes are deleted too."),
                row((
                    button("Keep it").on_press(move || deleting.set(false)),
                    button("Delete").danger().on_press(move || {
                        TASKS.update(|tasks| tasks.retain(|task| task.id != id));
                        OPEN_TASK.set(None);
                        toast("Task deleted");
                    }),
                ))
                .gap(8)
                .justify(Justify::End),
            ),
        ),
    ))
    .gap(16)
    .padding(20)
    .padding_top(32)
    .width(321)
    .border_left(1, THEME.get().border)
}

fn steps(task: Task) -> impl View {
    let id = task.id;
    let done = task.steps.iter().filter(|step| step.done).count();

    column((
        row((
            heading3("Steps").size(14),
            caption(f!("{done} of {task.steps.len()}")),
        ))
        .justify(Justify::Between)
        .align(Align::Center),
        each(
            task.steps.into_iter().enumerate(),
            |(n, _)| *n,
            move |(n, step)| checkbox(step.title, part_of(id, move |task| &mut task.steps[n].done)),
        ),
    ))
}

fn day_options() -> impl Iterator<Item = (usize, String)> {
    DAYS.iter()
        .enumerate()
        .map(|(day, (name, date))| (day, f!("{name} {date}")))
}

fn time_options() -> impl Iterator<Item = (u32, String)> {
    [30, 60, 90, 120, 180]
        .into_iter()
        .map(|minutes| (minutes, duration(minutes)))
}

// ------------------------------------------------------------------------------------- A new task

fn new_task_dialog() -> impl View {
    dialog(&ADDING, "New task", new_task_form())
}

#[widget]
fn new_task_form() -> impl View {
    let draft = use_state(Task {
        id: 0,
        title: String::new(),
        project: PROJECT.get().unwrap_or(PROJECTS[0]),
        day: DAY.get(),
        minutes: 60,
        started: false,
        done: false,
        steps: vec![],
        notes: String::new(),
    });

    let add = move || {
        let mut task = draft.get();
        if task.title.trim().is_empty() {
            return;
        }
        task.id = TASKS.with(|tasks| tasks.iter().map(|task| task.id).max().unwrap_or(0) + 1);
        DAY.set(task.day);
        OPEN_TASK.set(Some(task.id));
        toast(("Added to ", DAYS[task.day].0));
        TASKS.update(|tasks| tasks.push(task));
        ADDING.set(false);
    };

    column((
        text_field("Title", draft.bind(|task| &mut task.title))
            .placeholder("What needs doing?")
            .on_submit(add),
        select(
            "Project",
            draft.bind(|task| &mut task.project),
            PROJECTS.map(|name| (name, name)),
        ),
        select("Day", draft.bind(|task| &mut task.day), day_options()),
        select("Time", draft.bind(|task| &mut task.minutes), time_options()),
        row((
            button("Cancel").on_press(|| ADDING.set(false)),
            button("Add task")
                .primary()
                .disabled(draft.with(|task| task.title.trim().is_empty()))
                .on_press(add),
        ))
        .gap(8)
        .justify(Justify::End),
    ))
    .gap(16)
}

// ---------------------------------------------------------------------------------------- Content

fn sample_tasks() -> Vec<Task> {
    let [boathouse, garden, market, website] = PROJECTS;
    let (started, done) = (true, true);

    let mut tasks = vec![
        task("Draw the new slipway", boathouse, 1, 120, started, !done),
        task("Price the cedar cladding", boathouse, 1, 60, started, !done),
        task(
            "Confirm crane access with the harbour",
            boathouse,
            1,
            30,
            !started,
            !done,
        ),
        task(
            "Choose planters that can take the wind",
            garden,
            1,
            60,
            !started,
            !done,
        ),
        task(
            "Send the stall map to the electrician",
            market,
            1,
            30,
            !started,
            !done,
        ),
        task("Rewrite the opening hours", website, 1, 30, !started, !done),
        task("Book the soil delivery", garden, 1, 30, started, done),
        task(
            "Compare quotes for string lights",
            market,
            1,
            60,
            started,
            done,
        ),
        task("Measure the old rails", boathouse, 0, 120, started, done),
        task(
            "Pick the photos for the front page",
            website,
            0,
            90,
            started,
            done,
        ),
        task(
            "Call the roofer about the drains",
            garden,
            0,
            30,
            started,
            done,
        ),
        task(
            "List the stalls that need power",
            market,
            0,
            60,
            started,
            done,
        ),
        task(
            "Walk the site with the engineer",
            boathouse,
            2,
            180,
            !started,
            !done,
        ),
        task("Plan the watering", garden, 2, 90, !started, !done),
        task("Order the signs", market, 2, 60, !started, !done),
        task("Test the contact form", website, 3, 60, !started, !done),
        task("Lay out the herb beds", garden, 3, 120, !started, !done),
        task("Agree on the road closure", market, 4, 90, !started, !done),
        task("Review the week", website, 4, 30, !started, !done),
    ];
    for (task, id) in tasks.iter_mut().zip(1..) {
        task.id = id;
    }

    tasks[0].steps = [
        ("Mark the high tide line", true),
        ("Trace the old rails", true),
        ("Draw the section at 1:20", false),
        ("Send it to the engineer", false),
    ]
    .map(|(title, done)| Step {
        title: title.to_string(),
        done,
    })
    .to_vec();
    tasks[0].notes = "The rails sit 40 mm low at the river end. Keep the winch where it is and \
        replace the last two sleepers instead."
        .to_string();
    tasks
}

fn task(
    title: &str,
    project: &'static str,
    day: usize,
    minutes: u32,
    started: bool,
    done: bool,
) -> Task {
    Task {
        id: 0,
        title: title.to_string(),
        project,
        day,
        minutes,
        started,
        done,
        steps: vec![],
        notes: String::new(),
    }
}

fn main() {
    app("Planner").size(1200, 760).run(planner);
}
