//! What differs between a desktop process and a page.

#[cfg(not(target_family = "wasm"))]
mod it {
    use std::time::{SystemTime, UNIX_EPOCH};

    pub const NAME: &str = "desktop";

    pub fn init() {}

    /// The arguments of the program: case, mode and `cached`.
    pub fn args() -> Vec<String> {
        std::env::args().skip(1).collect()
    }

    pub fn log(line: &str) {
        println!("{line}");
    }

    pub fn quiet() {}

    pub fn done(cx: &mut gpui::App) {
        cx.quit();
    }

    /// Milliseconds since the process was started; `T0` holds that moment in nanoseconds.
    pub fn since_start() -> f64 {
        let start: u128 = std::env::var("T0").expect("T0").parse().expect("a number");
        let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970");
        (now.as_nanos() - start) as f64 / 1e6
    }
}

#[cfg(target_family = "wasm")]
mod it {
    use wasm_bindgen::prelude::wasm_bindgen;

    pub const NAME: &str = "web";

    #[wasm_bindgen(inline_js = "
export function js_log(line) { console.log(line); }
export function js_args() { return new URLSearchParams(location.search).get('args'); }
export function js_quiet() { window.benching = true; }
export function js_now() { return performance.now(); }
")]
    extern "C" {
        fn js_log(line: &str);
        fn js_args() -> String;
        fn js_quiet();
        fn js_now() -> f64;
    }

    pub fn init() {
        gpui_platform::web_init();
    }

    pub fn args() -> Vec<String> {
        js_args().split(' ').map(String::from).collect()
    }

    pub fn log(line: &str) {
        js_log(line);
    }

    /// From here on the page asks for no frames, so only the benchmark draws.
    pub fn quiet() {
        js_quiet();
    }

    pub fn done(_: &mut gpui::App) {
        js_log("DONE");
    }

    /// Milliseconds since the start of the navigation.
    pub fn since_start() -> f64 {
        js_now()
    }
}

pub use it::*;
