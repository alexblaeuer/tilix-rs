//! Compiles the GSettings schema so `cargo run` works without installing anything.

use std::{env, process::Command};

fn main() {
    println!("cargo::rerun-if-changed=data");
    let out_dir = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let status = Command::new("glib-compile-schemas")
        .args(["--strict", "--targetdir", &out_dir, "data"])
        .status()
        .expect("glib-compile-schemas is required (Ubuntu: libglib2.0-dev-bin)");
    assert!(status.success(), "the GSettings schema does not compile");
}
