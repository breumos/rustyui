//! The screens in the pictures of the docs site, `website/public/images/shots`.
//!
//! See one with `cargo run --example docs_shots -- buttons dark`. The names are in [`SHOTS`], and
//! the theme is `light` (the default) or `dark`.
//!
//! To make every picture again, run this at the root of the repository on Linux, with `Xvfb`,
//! `xdotool` and ImageMagick installed:
//!
//! ```sh
//! cargo build -p rustyui --example docs_shots
//! Xvfb :99 -screen 0 1600x1600x24 & server=$!
//! export DISPLAY=:99 GPUI_X11_SCALE_FACTOR=2
//! unset WAYLAND_DISPLAY
//! sleep 1
//! for name in text layout buttons pressable fields choices lists media overlays todo styling theme
//! do
//!     for theme in light dark; do
//!         xdotool mousemove 0 0
//!         target/debug/examples/docs_shots $name $theme & app=$!
//!         sleep 4
//!         window=$(xdotool search --name '^docs shot$' | tail -1)
//!         # The pictures of `pressable` show the look under the pointer.
//!         [ $name = pressable ] && xdotool mousemove --window $window 250 160
//!         sleep 1
//!         import -window $window png:- | convert png:- -strip -define png:compression-level=9 \
//!             website/public/images/shots/$name-$theme.png
//!         kill $app; wait $app
//!     done
//! done
//! kill $server
//! ```

use rustyui::prelude::*;
use std::time::Duration;

/// The name of a picture, the height of its window and what it shows.
type Shot = (&'static str, u32, fn() -> AnyView);

/// The windows are 720 wide, and the one of `todo` 360.
const SHOTS: [Shot; 12] = [
    ("text", 316, || text_shot().view()),
    ("layout", 408, || layout_shot().view()),
    ("buttons", 196, || buttons_shot().view()),
    ("pressable", 224, || pressable_shot().view()),
    ("fields", 348, || fields_shot().view()),
    ("choices", 268, || choices_shot().view()),
    ("lists", 332, || lists_shot().view()),
    ("media", 212, || media_shot().view()),
    ("overlays", 380, || overlays_shot().view()),
    ("todo", 336, || todo_shot().view()),
    ("styling", 342, || styling_shot().view()),
    ("theme", 292, || theme_shot().view()),
];

/// The picture that the first argument names.
fn shot() -> Shot {
    let name = std::env::args().nth(1).unwrap_or_default();
    let found = SHOTS.into_iter().find(|shot| shot.0 == name);
    found.unwrap_or_else(|| {
        let names: Vec<&str> = SHOTS.iter().map(|shot| shot.0).collect();
        eprintln!("usage: docs_shots <{}> [light|dark]", names.join("|"));
        std::process::exit(2);
    })
}

fn dark() -> bool {
    std::env::args().nth(2).as_deref() == Some("dark")
}

fn main() {
    let (name, height, _) = shot();
    // The to-do app keeps to the left, so a wide window would be mostly empty.
    let width = if name == "todo" { 360 } else { 720 };
    app("docs shot").size(width, height).run(screen);
}

#[widget]
fn screen() -> impl View {
    let (name, _, content) = shot();

    use_effect((name, dark()), |input| {
        THEME.set(match input {
            ("theme", false) => FOREST,
            ("theme", true) => FOREST_NIGHT,
            (_, false) => Theme::light(),
            (_, true) => Theme::dark(),
        });
    });

    column(content()).padding(24).grow()
}

fn muted(line: &str) -> impl View {
    text(line).color(THEME.get().muted_text)
}

fn card<S: Style>(it: S) -> S {
    let theme = THEME.get();
    it.padding(16)
        // Without a background, a shadow shows through the box.
        .background(theme.background)
        .border(1, theme.border)
        .radius(theme.radius * 1.5)
}

fn text_shot() -> impl View {
    let (guests, price) = (24, 18.5);

    row((
        column((
            heading1("Heading 1"),
            heading2("Heading 2"),
            heading3("Heading 3"),
            heading4("Heading 4"),
            heading5("Heading 5"),
            heading6("Heading 6"),
        ))
        .gap(10)
        .width(190),
        column((
            text("One long table on the quay, from half past six."),
            text("Bring a warm coat").bold(),
            text("Supper for everyone").size(20),
            muted("The fire is lit once it gets dark."),
            row((
                text("Italic").italic(),
                text("Underlined").underline(),
                text("Struck through").strikethrough(),
            ))
            .gap(16),
            text(f!("{guests} guests so far, ${price:.2} each")),
            text(
                "The kitchen is small, so tell us about allergies when you book. If it rains, \
                 supper moves into the boathouse, where there is room for everyone but not for \
                 the fire, and dessert is served by the door.",
            )
            .max_lines(2),
        ))
        .gap(12)
        .grow(),
    ))
    .gap(32)
}

fn layout_shot() -> impl View {
    let theme = THEME.get();
    let stat = |name, value| {
        card(column((muted(name), text(value).size(24).bold())))
            .gap(4)
            .grow()
    };
    let visit = |(time, who): (&str, &str)| {
        row((text(who), spacer(), muted(time)))
            .gap(8)
            .padding_right(16)
    };
    let visits = [
        ("09:00", "Frame repair, Mira Holt"),
        ("11:30", "Wheel build, Jonas Berg"),
        ("13:00", "Gear tuning, Noor Haddad"),
        ("15:00", "Brake service, Ada Lindqvist"),
        ("16:30", "New saddle, Tomas Vale"),
    ];

    column((
        row((
            heading2("Workshop"),
            spacer(),
            button("Export"),
            button("New booking").primary(),
        ))
        .gap(8)
        .align(Align::Center),
        divider(),
        row((
            stat("Open jobs", "12"),
            stat("Due this week", "5"),
            stack((
                column(()).height(99).radius(9).background(theme.primary),
                column((text("Ready to collect"), text("3").size(24).bold()))
                    .gap(4)
                    .padding(17)
                    .color(theme.on_primary),
            ))
            .grow(),
        ))
        .gap(12),
        card(column((
            heading4("Today"),
            scroll(each(visits, |visit| visit.0, visit))
                .label("Visits today")
                .height(96)
                .gap(10),
        )))
        .gap(12),
    ))
    .gap(16)
}

fn buttons_shot() -> impl View {
    let group = |name, buttons| column((muted(name), buttons)).gap(8);

    row((
        column((
            group(
                "Variants",
                row((
                    button("Save draft"),
                    button("Publish").primary(),
                    button("Delete").danger(),
                    button("Archive").disabled(true),
                ))
                .gap(8),
            ),
            group(
                "Sizes",
                row((
                    button("Small").small(),
                    button("Default"),
                    button("Large").large(),
                ))
                .gap(8)
                .align(Align::Center),
            ),
        ))
        .gap(20)
        .width(384),
        column((
            group(
                "Icon buttons",
                row((
                    icon_button("edit", "Edit"),
                    icon_button("settings", "Settings"),
                    icon_button("plus", "Add").primary(),
                    icon_button("trash", "Delete").danger(),
                ))
                .gap(8),
            ),
            group(
                "Links",
                row((
                    link("Release notes", "https://github.com/breumos/rustyui"),
                    link("Undo", ""),
                ))
                .gap(20)
                .height(36)
                .align(Align::Center),
            ),
        ))
        .gap(20)
        .grow(),
    ))
    .gap(32)
}

fn pressable_shot() -> impl View {
    let theme = THEME.get();
    let plan = move |name, price, detail| {
        let content = column((
            text(name).bold(),
            text(price).size(22),
            text(detail).color(theme.muted_text),
        ))
        .gap(4);
        pressable(name, content)
            .padding(16)
            .border(1, theme.border)
            .radius(10)
            .grow()
            .hover(|it| it.background(theme.surface_hover).shadow(Shadow::Medium))
    };

    column((
        heading3("Choose a plan"),
        row((
            plan("Solo", "Free", "One boat, one owner"),
            plan("Crew", "$6 a month", "Shared with eight people"),
            plan("Club", "Sold out", "Opens again in spring")
                .disabled(true)
                .opacity(0.5),
        ))
        .gap(12),
    ))
    .gap(16)
}

#[widget]
fn fields_shot() -> impl View {
    let name = use_state("Mira Holt".to_string());
    let email = use_state(String::new());
    let password = use_state("correct horse".to_string());
    let fault =
        use_state("The back wheel clicks on every turn.\nIt got worse last week.".to_string());
    let notes = use_state(String::new());

    column((
        row((
            text_field("Name", name).grow(),
            text_field("Email", email)
                .placeholder("you@example.com")
                .grow(),
        ))
        .gap(12),
        text_field("Password", password).password(),
        row((
            text_area("What should we look at?", fault).rows(3).grow(),
            text_area("Anything else?", notes)
                .placeholder("Optional")
                .rows(3)
                .grow(),
        ))
        .gap(12),
        row((button("Cancel"), button("Send request").primary()))
            .gap(8)
            .justify(Justify::End),
    ))
    .gap(16)
}

#[widget]
fn choices_shot() -> impl View {
    let reminders = use_state(true);
    let newsletter = use_state(false);
    let ready = use_state(true);
    let delivery = use_state(false);
    let pickup = use_state("shop");
    let day = use_state("fri");
    let hour = use_state("9");

    row((
        column((
            heading4("Messages"),
            checkbox("Remind me the day before", reminders),
            checkbox("Send me the monthly letter", newsletter),
            divider(),
            switch("Text me when it is ready", ready),
            switch("Deliver it to my door", delivery),
        ))
        .gap(12)
        .width(300),
        column((
            radio_group(
                "Pick up",
                pickup,
                [
                    ("shop", "At the shop"),
                    ("courier", "By bike courier"),
                    ("locker", "From a locker"),
                ],
            ),
            row((
                select(
                    "Drop-off day",
                    day,
                    [("thu", "Thursday"), ("fri", "Friday"), ("sat", "Saturday")],
                )
                .grow(),
                select("Time", hour, [("9", "09:00"), ("13", "13:00")]).grow(),
            ))
            .gap(12),
        ))
        .gap(16)
        .grow(),
    ))
    .gap(40)
}

#[widget]
fn lists_shot() -> impl View {
    const NAMES: [&str; 6] = [
        "Mira Holt",
        "Jonas Berg",
        "Ada Lindqvist",
        "Tomas Vale",
        "Noor Haddad",
        "Elin Strand",
    ];

    let shown = use_state(0);
    let invoices = || {
        let invoice = |number: usize| {
            let name = NAMES[number % NAMES.len()];
            let (id, amount) = (1041 + number, 35 + (number * 37) % 160);
            row((
                column((
                    text(name),
                    text(("Invoice ", id)).color(THEME.get().muted_text),
                )),
                spacer(),
                text(f!("${amount}.00")),
                button("Open").small(),
            ))
            .gap(16)
            .align(Align::Center)
            .padding_y(6)
            .padding_right(16)
        };
        list(0..2400, |number| *number, invoice)
            .label("Invoices")
            .height(232)
    };

    tabs(
        "Money",
        shown,
        (
            tab("Invoices", invoices),
            tab("Quotes", || text("No open quotes.")),
            tab("Receipts", || text("No receipts yet.")),
        ),
    )
}

fn media_shot() -> impl View {
    // Image paths are relative to where the program is started, so this one is made absolute.
    const PICTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/images/sample.png");
    const ICONS: [&str; 12] = [
        "check", "x", "plus", "minus", "search", "menu", "settings", "trash", "edit", "info",
        "warning", "sun",
    ];

    column((
        row((
            image(PICTURE, "A mountain under a sun")
                .width(96)
                .height(96)
                .radius(10),
            column((
                heading3("Ridge walk"),
                muted("14 km, about five hours"),
                row((spinner(), muted("Loading the map")))
                    .gap(8)
                    .align(Align::Center),
            ))
            .gap(8),
            spacer(),
            decorative_image(PICTURE).width(48).height(48).radius(8),
            spinner(),
        ))
        .gap(16)
        .align(Align::Center),
        divider(),
        row(each(ICONS, |name| *name, |name| icon(name).size(20))).justify(Justify::Between),
    ))
    .gap(20)
}

#[widget]
fn overlays_shot() -> impl View {
    let open = use_state(true);
    let reason = use_state(String::new());

    // A toast leaves after four seconds, so it waits for the picture to be taken.
    use_effect((), |()| {
        spawn(async {
            sleep(Duration::from_secs(3)).await;
            toast("Changes saved");
        });
    });

    column((
        row((
            heading2("Boathouse refit"),
            spacer(),
            button("Share"),
            button("Delete project").danger(),
        ))
        .gap(8)
        .align(Align::Center),
        divider(),
        text("Replace the slipway rails before the autumn haul-out."),
        muted("18 tasks, 7 done"),
        dialog(
            open,
            "Delete the project?",
            (
                text("Its 18 tasks go with it. This cannot be undone."),
                text_field("Reason", reason).placeholder("Optional"),
                row((button("Cancel"), button("Delete").danger()))
                    .gap(8)
                    .justify(Justify::End),
            ),
        ),
    ))
    .gap(16)
}

#[derive(Clone, PartialEq)]
struct Todo {
    id: u32,
    title: &'static str,
    done: bool,
}

// Laid out as in `todo.rs`, with a few entries already in it.
fn todo_shot() -> impl View {
    let todos = [
        (1, "Buy milk", true),
        (2, "Call the harbour office", false),
        (3, "Oil the winch", false),
    ]
    .map(|(id, title, done)| Todo { id, title, done });

    column((
        heading1("Todos"),
        add_todo(),
        each(todos, |todo| todo.id, todo_row),
        text("2 left"),
    ))
    .gap(12)
}

#[widget]
fn add_todo() -> impl View {
    let title = use_state(String::new());

    row((text_field("New todo", title), button("Add"))).gap(8)
}

fn todo_row(todo: Todo) -> impl View {
    let mark = if todo.done { "[x]" } else { "[ ]" };
    let title = todo.title;
    row((
        button(f!("{mark} {title}")),
        icon_button("x", f!("Delete {title}")),
    ))
    .gap(8)
}

fn styling_shot() -> impl View {
    let theme = THEME.get();
    let badge = |label, background, color| {
        text(label)
            .padding_x(10)
            .padding_y(2)
            .radius(12)
            .background(background)
            .color(color)
    };
    let order = |title: &str, detail, done: bool, state| {
        card(row((
            column((
                text(title)
                    .bold()
                    .style_if(done, |it| it.strikethrough().color(theme.muted_text)),
                muted(detail),
            ))
            .gap(2),
            spacer(),
            state,
        )))
        .align(Align::Center)
        .shadow(Shadow::Small)
    };

    row((
        column((
            order(
                "Sail repair",
                "Paid on 2 June",
                true,
                badge("Done", theme.success, theme.on_success),
            ),
            order(
                "Hull cleaning",
                "Booked for Friday",
                false,
                badge("Due soon", theme.warning, theme.on_warning),
            ),
            order(
                "Mooring lines",
                "Waiting for the supplier",
                false,
                badge("Late", theme.danger, theme.on_danger),
            ),
        ))
        .gap(12)
        .width(390),
        column((
            text("Light, 300").size(18).weight(300),
            text("Bold, 700").size(18).weight(700),
            text("Italic").size(18).italic(),
            text("Underlined").size(18).underline(),
            text("In the primary colour").size(18).color(theme.primary),
            text("A left border")
                .padding_left(10)
                .padding_y(4)
                .border_left(3, theme.primary),
            text("A filled box")
                .padding_x(12)
                .padding_y(6)
                .radius(theme.radius)
                .background(theme.surface),
        ))
        .gap(12)
        .align(Align::Start)
        .grow(),
    ))
    .gap(32)
}

/// A theme of an app's own: the built-in one with other colours and rounder corners.
const FOREST: Theme = Theme {
    background: Color::new(0xfbfaf5),
    surface: Color::new(0xeeeee2),
    surface_hover: Color::new(0xe2e3d3),
    text: Color::new(0x1c2418),
    muted_text: Color::new(0x566150),
    border: Color::new(0xd5d8c6),
    primary: Color::new(0x2f6b3a),
    on_primary: Color::new(0xffffff),
    focus: Color::new(0x2f6b3a),
    radius: 12.,
    ..Theme::light()
};

const FOREST_NIGHT: Theme = Theme {
    background: Color::new(0x131a12),
    surface: Color::new(0x1e271c),
    surface_hover: Color::new(0x2a3527),
    text: Color::new(0xe8eedf),
    muted_text: Color::new(0xa3ae99),
    border: Color::new(0x354030),
    primary: Color::new(0x9bd78a),
    on_primary: Color::new(0x10230c),
    focus: Color::new(0x9bd78a),
    radius: 12.,
    ..Theme::dark()
};

#[widget]
fn theme_shot() -> impl View {
    let name = use_state("Kitchen garden".to_string());
    let water = use_state(true);
    let frost = use_state(true);
    let tab_open = use_state(0);

    column((tabs(
        "Settings",
        tab_open,
        (
            tab("Bed", move || {
                column((
                    text_field("Name", name),
                    checkbox("Remind me to water", water),
                    switch("Warn me about frost", frost),
                    row((button("Cancel"), button("Save bed").primary()))
                        .gap(8)
                        .justify(Justify::End),
                ))
                .gap(16)
            }),
            tab("Plants", || text("Sorrel, chives and two kinds of mint.")),
            tab("History", || text("Planted in April.")),
        ),
    ),))
}
