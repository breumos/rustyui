//! `bench run|idle <impl> <n>`, `bench list <impl>` and `bench first-frame`.

mod common;
mod driver;
mod first_frame;
mod raw;
mod ruiapp;

use common::{Kind, Setup};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (kind, n, virtual_list, drive) = match args[..] {
        ["run", kind, n] => (kind, n, false, true),
        ["idle", kind, n] => (kind, n, false, false),
        ["list", kind] => (kind, "10000", true, true),
        ["first-frame"] => return first_frame::run(),
        _ => panic!("bench run|idle <impl> <n>, bench list <impl>, or bench first-frame"),
    };
    let kind = match kind {
        "rustyui" => Kind::RustyUi,
        "gpui_raw" => Kind::Raw,
        "gpui_cached" => Kind::Cached,
        _ => panic!("unknown implementation {kind}"),
    };
    let n = n.parse().expect("a number of items");
    common::set_setup(Setup {
        kind,
        n,
        virtual_list,
        drive,
    });
    match kind {
        Kind::RustyUi => ruiapp::run(),
        _ => raw::run(),
    }
}
