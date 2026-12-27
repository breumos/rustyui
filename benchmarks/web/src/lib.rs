/// The web text system has no system fonts, so the app must bring its own.
pub fn add_fonts(cx: &mut gpui::App) {
    cx.text_system()
        .add_fonts(vec![
            include_bytes!("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf")
                .as_slice()
                .into(),
            include_bytes!("/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf")
                .as_slice()
                .into(),
        ])
        .expect("add fonts");
}

pub mod page;
