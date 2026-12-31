//! Puts the launcher's icon (`wool.ico`) into the executable
//! (`build_support/icon.rs`).

#[path = "build_support/icon.rs"]
mod icon;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build_support/icon.rs");
    icon::embed("wool.ico");
}
