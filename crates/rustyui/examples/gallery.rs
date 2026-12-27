//! Every widget and every variant, grouped in tabs. Run it with `cargo run --example gallery`.

use rustyui::{Text, prelude::*};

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

const TAGS: [&str; 9] = [
    "wrap", "starts", "a", "new", "line", "when", "the", "row", "is full",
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
        row((heading1("Gallery").size(24), switch("Dark mode", dark)))
            .justify(Justify::Between)
            .align(Align::Center),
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
                        tab("Styling", styling_page),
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
fn chip(label: &str) -> Text {
    text(label)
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
                    text("The last child is on top")
                        .bold()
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
                    button("Cancel").on_press(move || open.set(false)),
                    button("Delete").danger().on_press(move || {
                        open.set(false);
                        toast("Project deleted");
                    }),
                ))
                .gap(8)
                .justify(Justify::End),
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
                                icon_button("x", ("Remove item ", id)).on_press(move || {
                                    items.update(|all| all.retain(|other| *other != id));
                                }),
                            ))
                            .justify(Justify::Between)
                            .align(Align::Center)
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
        button("Open").on_press(move || toast(("Opened row ", n))),
    ))
    .justify(Justify::Between)
    .align(Align::Center)
}

// ---------------------------------------------------------------------------------------- Styling

#[widget]
fn styling_page() -> impl View {
    let done = use_state(true);
    let opened = use_state(0);
    let query = use_state(String::new());

    row((
        column((boxes(), alignment(), state_colors()))
            .gap(16)
            .width(410),
        column((text_styles(done), pressables(opened), control_sizes(query)))
            .gap(16)
            .grow(),
    ))
    .gap(24)
}

/// A look used in several places is a plain function.
fn panel<S: Style>(it: S) -> S {
    let theme = THEME.get();
    it.padding(12)
        .background(theme.background)
        .border(1, theme.border)
        .radius(theme.radius)
}

fn boxes() -> impl View {
    let theme = THEME.get();

    section(
        "boxes: padding, borders, shadows and opacity",
        (
            row((
                panel(text("Small")).shadow(Shadow::Small).grow(),
                panel(text("Medium")).shadow(Shadow::Medium).grow(),
                panel(text("Large")).shadow(Shadow::Large).grow(),
                panel(text("Faded")).opacity(0.5).grow(),
            ))
            .gap(12),
            row((
                text("border_left")
                    .padding_left(10)
                    .padding_y(4)
                    .border_left(3, theme.primary),
                text("border_bottom")
                    .padding_y(4)
                    .border_bottom(3, theme.primary),
                text("padding_x(20)")
                    .padding_x(20)
                    .padding_y(4)
                    .background(theme.surface),
            ))
            .gap(16)
            .align(Align::Center),
        ),
    )
}

/// The edge of a box, to show the room around what is in it.
fn outline<S: Style>(it: S) -> S {
    it.padding(4).border(1, THEME.get().border).radius(8)
}

fn alignment() -> impl View {
    let along = |name, justify| outline(row((chip(name), chip("two"))).gap(8).justify(justify));
    let across = |name, align| outline(row(chip(name)).align(align).height(72).grow());

    section(
        "alignment: justify, align and wrap",
        (
            along("justify Start", Justify::Start),
            along("Center", Justify::Center),
            along("End", Justify::End),
            along("Between", Justify::Between),
            row((
                across("Start", Align::Start),
                across("Center", Align::Center),
                across("End", Align::End),
                across("Stretch", Align::Stretch),
            ))
            .gap(8),
            row(each(TAGS, |tag| *tag, chip)).gap(8).wrap(),
        ),
    )
}

fn text_styles(done: State<bool>) -> impl View {
    let muted = THEME.get().muted_text;

    section(
        "text styles",
        (
            row((
                text("weight(300)").weight(300),
                text("weight(600)").weight(600),
                text("italic").italic(),
                text("underline").underline(),
                text("strikethrough").strikethrough(),
            ))
            .gap(12),
            text("A font by its name: Menlo").font("Menlo"),
            text("text_align(Align::Center)").text_align(Align::Center),
            text("text_align(Align::End)").text_align(Align::End),
            text(
                "max_lines(2): a long note about the slipway, the rails, the winch and the two \
                 sleepers at the river end ends in an ellipsis after its second line, however \
                 much more there is to say.",
            )
            .max_lines(2),
            checkbox("Done, which style_if strikes through", done),
            text("Water the herb beds").style_if(done.get(), |it| it.strikethrough().color(muted)),
        ),
    )
}

fn pressables(opened: State<i32>) -> impl View {
    let theme = THEME.get();
    let card = move |title, detail| {
        let content = column((text(title).bold(), text(detail).color(theme.muted_text))).gap(2);
        pressable(title, content)
            .padding(12)
            .border(1, theme.border)
            .grow()
            .hover(|it| it.background(theme.surface_hover).shadow(Shadow::Small))
            .pressed(|it| it.opacity(0.7))
    };

    section(
        "pressable: any content as one button",
        (
            row((
                card("Invoices", "3 to pay").on_press(move || opened.update(|n| *n += 1)),
                card("Archive", "Disabled").disabled(true),
            ))
            .gap(8),
            text(("Invoices opened: ", opened.get())).color(theme.muted_text),
        ),
    )
}

fn control_sizes(query: State<String>) -> impl View {
    section(
        "control sizes: small, default, large, width and grow",
        (
            row((
                button("Small").small(),
                button("Default"),
                button("Large").large(),
                icon_button("plus", "Add, small").primary().small(),
                icon_button("plus", "Add").primary(),
                icon_button("plus", "Add, large").primary().large(),
            ))
            .gap(8)
            .align(Align::Center),
            row((
                button("width(120)").width(120),
                button("grow").primary().grow(),
            ))
            .gap(8),
            row((
                text_field("Find", query)
                    .placeholder("A field that grows")
                    .hide_label()
                    .grow(),
                button("Find"),
            ))
            .gap(8),
        ),
    )
}

fn state_colors() -> impl View {
    let theme = THEME.get();
    let badge = |label, background, color| {
        text(label)
            .padding_x(10)
            .padding_y(2)
            .radius(12)
            .background(background)
            .color(color)
    };

    section(
        "success and warning colors",
        (row((
            badge("Paid", theme.success, theme.on_success),
            badge("Due soon", theme.warning, theme.on_warning),
            text("Saved").color(theme.success),
            text("The disk is almost full").color(theme.warning),
        ))
        .gap(12)
        .align(Align::Center),),
    )
}

fn main() {
    app("Gallery").run(gallery);
}
