//! Every widget and every variant, grouped in tabs. Run it with `cargo run --example gallery`.

use rustyui::prelude::*;

/// Image paths are relative to where the program is started, so this one is made absolute.
const PICTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/images/sample.png");

const ICONS: [&str; 17] = [
    "check",
    "x",
    "plus",
    "minus",
    "search",
    "menu",
    "settings",
    "trash",
    "edit",
    "info",
    "warning",
    "sun",
    "moon",
    "chevron_up",
    "chevron_down",
    "chevron_left",
    "chevron_right",
];

const FRUITS: [(&str, &str); 3] = [
    ("apple", "Apple"),
    ("banana", "Banana"),
    ("cherry", "Cherry"),
];

#[derive(Clone, Copy, Default, PartialEq)]
enum Plan {
    #[default]
    Free,
    Pro,
    Team,
}

const PLANS: [(Plan, &str); 3] = [
    (Plan::Free, "Free"),
    (Plan::Pro, "Pro"),
    (Plan::Team, "Team"),
];

/// What the tabs need to keep their columns apart. It fills the window at its first size.
const PAGE_WIDTH: i32 = 860;

/// What the Inputs tab edits.
#[derive(Clone, Default, PartialEq)]
struct Form {
    name: String,
    password: String,
    search: String,
    notes: String,
    agreed: bool,
    alerts: bool,
    fruit: &'static str,
    plan: Plan,
}

#[widget]
fn gallery() -> impl View {
    let open_tab = use_state(0);
    let dark = use_state(false);
    // Kept here because a tab starts again each time it is opened.
    let form = use_state(Form {
        agreed: true,
        alerts: true,
        ..Form::default()
    });

    use_effect(dark.get(), |dark| {
        THEME.set(if dark { Theme::dark() } else { Theme::light() });
    });

    column((
        row((
            heading1("Gallery").size(24),
            spacer(),
            switch("Dark mode", dark),
        ))
        .center(),
        // In a small window the page scrolls both ways, under the header.
        scroll(
            scroll(
                column(tabs(
                    "Widget groups",
                    open_tab,
                    (
                        tab("Layout", layout_page),
                        tab("Text", text_page),
                        tab("Buttons", buttons_page),
                        tab("Inputs", move || inputs_page(form)),
                        tab("Overlays", overlays_page),
                        tab("Lists", lists_page),
                    ),
                ))
                .width(PAGE_WIDTH),
            )
            .horizontal(),
        )
        .grow(),
    ))
    .gap(12)
    .padding(16)
    .grow()
}

/// A title with things below it.
fn section(title: &str, children: impl IntoChildren) -> impl View {
    column((heading2(title).size(14), children.into_children())).gap(8)
}

/// A label on a panel, to make the shape of a layout visible.
/// `use<>` says that the view does not borrow `label`, so it can be a temporary.
fn chip(label: &str) -> impl View + use<> {
    column(text(label))
        .padding(8)
        .radius(6)
        .background(THEME.get().surface)
}

fn layout_page() -> impl View {
    let theme = THEME.get();

    row((
        column((
            section(
                "row and gap",
                row((chip("One"), chip("Two"), chip("Three"))).gap(8),
            ),
            section("spacer", row((chip("Left"), spacer(), chip("Right")))),
            section(
                "divider",
                (
                    divider(),
                    row((text("Left"), divider().vertical(), text("Right"))).gap(8),
                ),
            ),
            section(
                "grow and center",
                row((
                    chip("Fixed"),
                    column(chip("Centered in the space that is left"))
                        .grow()
                        .center(),
                ))
                .gap(8),
            ),
            section(
                "stack",
                stack((
                    column(()).height(48).radius(8).background(theme.primary),
                    column(text("The last child is on top").bold())
                        .padding(14)
                        .color(theme.on_primary),
                )),
            ),
        ))
        .gap(16)
        .width(410),
        column((
            section(
                "scroll",
                scroll(each(1..=20, |n| *n, |n| text(("Line ", n))))
                    .height(160)
                    .gap(4)
                    .padding(8)
                    .radius(6)
                    .background(theme.surface),
            ),
            section(
                "scroll, horizontal",
                scroll(each(1..=12, |n| *n, |n| chip(&f!("Card {n}"))))
                    .horizontal()
                    .gap(8),
            ),
        ))
        .gap(16)
        .grow(),
    ))
    .gap(24)
}

fn text_page() -> impl View {
    let theme = THEME.get();
    let count = 3;
    let price = 4.5;

    row((
        column((
            heading1("Heading 1"),
            heading2("Heading 2"),
            heading3("Heading 3"),
            heading4("Heading 4"),
            heading5("Heading 5"),
            heading6("Heading 6"),
        ))
        .gap(8)
        .width(250),
        column((
            section(
                "text",
                (
                    text("Plain text"),
                    text("Bold text").bold(),
                    text("Text at size 20").size(20),
                    text("Muted text").color(theme.muted_text),
                    text(("A group: ", count, " items")),
                    text(f!("With f!: {count} items for ${price:.2}")),
                ),
            ),
            section(
                "icon (point at one for its name)",
                row(each(ICONS, |name| *name, |name| tooltip(name, icon(name)))).gap(10),
            ),
            row((
                icon("info").size(24).color(theme.primary),
                text("An icon with a size and a color"),
            ))
            .gap(8)
            .center(),
            section(
                "image, decorative_image and spinner",
                row((
                    image(PICTURE, "A mountain under a sun")
                        .width(72)
                        .height(72)
                        .radius(8),
                    decorative_image(PICTURE).width(40).height(40),
                    spinner(),
                    spinner().label("Loading the picture"),
                ))
                .gap(16)
                .center(),
            ),
        ))
        .gap(16)
        .grow(),
    ))
    .gap(24)
}

#[widget]
fn buttons_page() -> impl View {
    let presses = use_state(0);
    let press = move || presses.update(|n| *n += 1);

    column((
        section(
            "button: secondary, primary and danger",
            row((
                button("Secondary").on_press(press),
                button("Primary").primary().on_press(press),
                button("Danger").danger().on_press(press),
            ))
            .gap(8),
        ),
        section(
            "button, disabled",
            row((
                button("Secondary").disabled(true),
                button("Primary").primary().disabled(true),
                button("Danger").danger().disabled(true),
            ))
            .gap(8),
        ),
        section(
            "icon_button: plain, primary, danger and disabled",
            row((
                icon_button("settings", "Settings").on_press(press),
                icon_button("plus", "Add").primary().on_press(press),
                icon_button("trash", "Delete").danger().on_press(press),
                icon_button("edit", "Edit").disabled(true),
            ))
            .gap(8),
        ),
        section(
            "link",
            row((
                link("Opens a web page", "https://github.com/breumos/rustyui"),
                link("Runs a function", "").on_press(press),
                link("Disabled", "").disabled(true),
            ))
            .gap(16),
        ),
        divider(),
        row((
            text((
                "Pressed ",
                presses.get(),
                if presses.get() == 1 {
                    " time"
                } else {
                    " times"
                },
            )),
            when(presses.get() > 0, || {
                button("Reset").on_press(move || presses.set(0))
            }),
        ))
        .gap(12)
        .height(32)
        .center(),
    ))
    .gap(16)
}

fn inputs_page(form: State<Form>) -> impl View {
    row((
        column((
            text_field("Name", form.bind(|f| &mut f.name))
                .placeholder("Ada Lovelace")
                .on_submit(move || toast(("Hello ", form.get().name))),
            text_field("Password", form.bind(|f| &mut f.password)).password(),
            text_field("Search", form.bind(|f| &mut f.search))
                .placeholder("Search, label hidden")
                .hide_label(),
            text_field("Name, disabled", form.bind(|f| &mut f.name))
                .placeholder("Follows the name above")
                .disabled(true),
            text_area("Notes", form.bind(|f| &mut f.notes))
                .placeholder("Several lines")
                .rows(3),
            text_area("Notes, disabled", form.bind(|f| &mut f.notes))
                .placeholder("Disabled, label hidden")
                .rows(2)
                .hide_label()
                .disabled(true),
        ))
        .gap(12)
        .width(260),
        column((
            checkbox("I agree", form.bind(|f| &mut f.agreed)),
            checkbox("Checkbox, disabled", form.bind(|f| &mut f.agreed)).disabled(true),
            switch("Email alerts", form.bind(|f| &mut f.alerts)),
            switch("Switch, disabled", form.bind(|f| &mut f.alerts)).disabled(true),
            select("Fruit", form.bind(|f| &mut f.fruit), FRUITS).placeholder("Choose a fruit"),
            select("Fruit again", form.bind(|f| &mut f.fruit), FRUITS)
                .placeholder("Label hidden")
                .hide_label(),
            select("Fruit, disabled", form.bind(|f| &mut f.fruit), FRUITS)
                .placeholder("Choose a fruit")
                .disabled(true),
        ))
        .gap(8)
        .width(260),
        column((
            radio_group("Plan", form.bind(|f| &mut f.plan), PLANS),
            radio_group("Plan, disabled", form.bind(|f| &mut f.plan), PLANS).disabled(true),
            divider(),
            radio_group("Plan, label hidden", form.bind(|f| &mut f.plan), PLANS).hide_label(),
        ))
        .gap(12)
        .width(260),
    ))
    .gap(24)
}

#[widget]
fn overlays_page() -> impl View {
    let open = use_state(false);
    let reason = use_state(String::new());

    column((
        section(
            "dialog",
            row(button("Delete project...").on_press(move || open.set(true))),
        ),
        dialog(
            open,
            "Delete the project?",
            (
                text("This cannot be undone."),
                text_field("Reason", reason).placeholder("Optional"),
                row((
                    spacer(),
                    button("Cancel").on_press(move || open.set(false)),
                    button("Delete").danger().on_press(move || {
                        open.set(false);
                        toast("Project deleted");
                    }),
                ))
                .gap(8),
            ),
        ),
        section(
            "tooltip (point at a button, or Tab to it)",
            row((
                tooltip("Saves your changes", button("Save")),
                tooltip("Search", icon_button("search", "Search")),
            ))
            .gap(8),
        ),
        section(
            "toast and toast_error",
            row((
                button("Show a toast").on_press(|| toast("Saved")),
                button("Show an error").on_press(|| toast_error("Could not save")),
            ))
            .gap(8),
        ),
    ))
    .gap(16)
}

#[widget]
fn lists_page() -> impl View {
    let items = use_state(vec![1, 2, 3]);
    let next = use_state(4);
    let view = use_state(0);

    row((
        column(section(
            "list: 10,000 rows, only the visible ones are built",
            list(1..=10_000, |n| *n, list_row).gap(4).height(420),
        ))
        .width(410),
        column((
            section(
                "each and when",
                (
                    row(button("Add an item").on_press(move || {
                        let id = next.get();
                        items.update(|all| all.push(id));
                        next.set(id + 1);
                    })),
                    each(
                        items.get(),
                        |id| *id,
                        move |id| {
                            row((
                                text(("Item ", id)),
                                spacer(),
                                icon_button("x", ("Remove item ", id)).on_press(move || {
                                    items.update(|all| all.retain(|other| *other != id));
                                }),
                            ))
                            .center()
                        },
                    ),
                    when(items.get().is_empty(), || {
                        text("No items").color(THEME.get().muted_text)
                    }),
                ),
            ),
            divider(),
            section(
                "tabs, disabled",
                tabs(
                    "Views",
                    view,
                    (
                        tab("Day", || text("These tabs do not react.")),
                        tab("Week", || text("Week")),
                    ),
                )
                .disabled(true),
            ),
        ))
        .gap(16)
        .grow(),
    ))
    .gap(24)
}

fn list_row(n: i32) -> impl View {
    row((
        text(("Row ", n)),
        spacer(),
        button("Open").on_press(move || toast(("Opened row ", n))),
    ))
    .center()
}

fn main() {
    app("Gallery").run(gallery);
}
