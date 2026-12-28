//! Styling: a gradient header, cards in a grid, a badge, an avatar, hover and truncate.
//!
//! Run it with `cargo run --example styling`, or add `-- dark` for the dark theme.

use rustyui::prelude::*;

/// An app-wide colour with a light and a dark value, like a CSS variable.
static BRAND: ColorToken = color_token(0x2563eb, 0x60a5fa);

struct Member {
    name: &'static str,
    role: &'static str,
    status: &'static str,
    hue: u32,
}

const TEAM: [Member; 6] = [
    Member {
        name: "Ada Lovelace",
        role: "Engineering lead",
        status: "Online",
        hue: 0x7c3aed,
    },
    Member {
        name: "Grace Hopper",
        role: "Compilers",
        status: "Away",
        hue: 0xea580c,
    },
    Member {
        name: "Katherine Johnson",
        role: "Orbital mechanics and trajectory analysis",
        status: "Online",
        hue: 0x0d9488,
    },
    Member {
        name: "Alan Turing",
        role: "Research",
        status: "Online",
        hue: 0xdb2777,
    },
    Member {
        name: "Margaret Hamilton",
        role: "Flight software",
        status: "Away",
        hue: 0x2563eb,
    },
    Member {
        name: "Linus Torvalds",
        role: "Kernel",
        status: "Online",
        hue: 0x65a30d,
    },
];

fn main() {
    if std::env::args().nth(1).as_deref() == Some("dark") {
        THEME.set(Theme::dark());
    }
    app("Styling").size(960, 440).run(page);
}

fn page() -> impl View {
    column((
        header(),
        // The container builds its content by the room it gets: one, two or three columns.
        container(|size| {
            let columns = if size.width < 600. {
                1
            } else if size.width < 900. {
                2
            } else {
                3
            };
            grid(each(TEAM, |member| member.name, card))
                .columns(columns)
                .gap(16)
                .width(FULL)
        })
        .padding(24)
        .grow(),
    ))
}

fn header() -> impl View {
    column((
        heading2("Team").color(WHITE),
        text("Six people, one grid. Hover a card.").color(WHITE.alpha(0.8)),
    ))
    .gap(4)
    .padding(24)
    .background(linear_gradient(90, 0x2563eb, 0x7c3aed))
}

fn card(member: Member) -> impl View {
    let theme = THEME.get();
    let more = text("Open")
        .size(12)
        .color(theme.muted_text)
        .group_hover(|it| it.color(BRAND));

    column((
        row((
            avatar(&member),
            column((
                text(member.name).bold().truncate(),
                text(member.role)
                    .size(13)
                    .color(theme.muted_text)
                    .truncate(),
            ))
            .grow(),
        ))
        .gap(12)
        .align(Align::Center),
        row((badge(member.status), spacer(), more)).align(Align::Center),
    ))
    .gap(16)
    .padding(16)
    .background(theme.background)
    .border(1, theme.border)
    .radius(12)
    .shadow(Shadow::Small)
    .cursor(Cursor::Pointer)
    .hover(|it| it.border_color(BRAND).shadow(Shadow::Medium))
    .group()
}

/// A circle with the initials of a name on a colour.
fn avatar(member: &Member) -> impl View {
    let initials: String = member
        .name
        .split(' ')
        .filter_map(|word| word.chars().next())
        .collect();
    column(text(initials).bold().color(WHITE))
        .width(44)
        .height(44)
        .radius_full()
        .background(member.hue)
        .align(Align::Center)
        .justify(Justify::Center)
}

/// A small pill in the brand colour.
fn badge(label: &'static str) -> impl View {
    text(label)
        .size(12)
        .weight(600)
        .color(BRAND)
        .padding_x(8)
        .padding_y(2)
        .radius_full()
        .background(BRAND.get().alpha(0.12))
}
