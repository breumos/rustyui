//! How tall the content of a `scroll` is, in a frame of a known height and in one of no height.

use rustyui::{prelude::*, testing};

/// A text below the frame shows how much room the frame takes.
fn in_a_column(frame: impl View) -> impl View {
    column((frame, text("After"))).align(Align::Start)
}

fn frame(content_height: i32) -> rustyui::Scroll {
    scroll(text("Content").height(content_height))
}

fn definite_short() -> impl View {
    in_a_column(frame(40).height(100))
}

fn definite_tall() -> impl View {
    in_a_column(frame(300).height(100))
}

fn indefinite_short() -> impl View {
    in_a_column(frame(40))
}

fn indefinite_tall() -> impl View {
    in_a_column(frame(300).max_height(100))
}

/// The height of the frame and of its content.
fn heights<V: View + 'static>(root: fn() -> V) -> (f32, f32) {
    let mut app = testing::open(root);
    let content = app.bounds("Content");
    let frame = app.bounds("After").origin.y - content.origin.y;
    (frame.into(), content.size.height.into())
}

#[test]
fn in_a_frame_of_a_known_height_the_frame_keeps_it_and_the_content_its_own() {
    assert_eq!(heights(definite_short), (100., 40.));
    assert_eq!(heights(definite_tall), (100., 300.));
}

#[test]
fn in_a_frame_of_no_height_the_content_is_measured_first() {
    assert_eq!(heights(indefinite_short), (40., 40.));
    assert_eq!(heights(indefinite_tall), (100., 300.));
}
