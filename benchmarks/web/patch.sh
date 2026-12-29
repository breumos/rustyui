#!/bin/sh
# RustyUI does not build or start in a browser as it is. This makes patched/, a copy that does.
# Nothing under ../../crates changes.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$here/../..
rm -rf "$here/patched"
mkdir -p "$here/patched"
cp -r "$root/crates" "$root/Cargo.toml" "$root/Cargo.lock" "$here/patched/"
# gpui_platform's default feature is `multithreaded`, which needs nightly Rust on wasm.
sed -i 's/^gpui_platform = { version = "=0.3.0", features/gpui_platform = { version = "=0.3.0", default-features = false, features/' \
    "$here/patched/Cargo.toml"
grep -q 'default-features = false' "$here/patched/Cargo.toml"
# GPUI's clock is web_time, which is std::time everywhere but in a browser.
sed -i 's/^gpui_platform.workspace = true$/gpui_platform.workspace = true\nweb-time = "1.1"/' "$here/patched/crates/rustyui/Cargo.toml"
for file in $(grep -rl 'Instant' "$here/patched/crates/rustyui/src"); do
    sed -i 's/std::time::Instant/web_time::Instant/g; s/std::time::{Duration, Instant}/web_time::{Duration, Instant}/' "$file"
    if grep -q '    time::.*Instant' "$file"; then
        sed -i 's/time::{Duration, Instant},/time::Duration,/; /^    time::Instant,$/d; s/^use std::{$/use web_time::Instant;\nuse std::{/' "$file"
    fi
    grep -q 'web_time::' "$file"
done
# A browser lends GPUI no fonts and RustyUI has no way to pass one in: load one, and choose it.
sed -i 's|^    gpui_base::init(cx);$|    #[cfg(target_family = "wasm")]\n    cx.text_system()\n        .add_fonts(vec![\n            include_bytes!("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf").as_slice().into(),\n            include_bytes!("/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf").as_slice().into(),\n        ])\n        .expect("add fonts");\n    gpui_base::init(cx);|; s|^    if !cfg!(any(target_os = "linux", target_os = "freebsd")) {$|    if !cfg!(any(target_os = "linux", target_os = "freebsd", target_family = "wasm")) {|' \
    "$here/patched/crates/rustyui/src/app.rs"
grep -q 'add_fonts' "$here/patched/crates/rustyui/src/app.rs"
grep -q 'target_family = "wasm")) {' "$here/patched/crates/rustyui/src/app.rs"
