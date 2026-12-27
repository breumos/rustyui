//! What the benchmark asks of the page around it.

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(inline_js = "
export function log(line) { console.log(line); }
export function items() { return Number(new URLSearchParams(location.search).get('n')); }
export function stop_frames() { window.benching = true; }
")]
extern "C" {
    pub fn log(line: &str);
    pub fn items() -> usize;
    /// From here on the page asks for no frames, so only the benchmark draws.
    pub fn stop_frames();
}
