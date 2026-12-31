//! Builds the icon into the program.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=data");
    let to = std::path::Path::new(&std::env::var("OUT_DIR").expect("cargo sets it")).join("triveni.gresource");
    let status = Command::new("glib-compile-resources")
        .args(["--sourcedir=data", "data/triveni.gresource.xml"])
        .arg(format!("--target={}", to.display()))
        .status()
        .expect("glib-compile-resources, of glib2-devel");
    assert!(status.success(), "the resources do not compile");
}
