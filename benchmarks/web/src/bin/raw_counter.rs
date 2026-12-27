use gpui::{
    AppContext, Context, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, WindowOptions, div, px, rgb,
};

struct Counter(u32);

impl Render for Counter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(0xffffff))
            .font_family("Liberation Sans")
            .text_color(rgb(0x000000))
            .text_size(px(32.))
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .child(format!("Count {}", self.0))
            .child(
                div()
                    .id("add")
                    .w(px(160.))
                    .h(px(60.))
                    .bg(rgb(0x88bbff))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child("Add")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.0 += 1;
                        cx.notify();
                    })),
            )
    }
}

fn main() {
    gpui_platform::web_init();
    gpui_platform::single_threaded_web().run(|cx| {
        rustyui_web_bench::add_fonts(cx);
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Counter(0)))
            .detach();
        cx.activate(true);
    });
}
