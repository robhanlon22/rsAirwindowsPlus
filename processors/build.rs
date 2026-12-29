//! Declare the shared processor macros’ native-only feature names to rustc.
fn main() {
    // plugin! declares entry points only in the standalone native crates.
    println!("cargo::rustc-check-cfg=cfg(feature, values(\"au\", \"clap\", \"vst3\"))");
    println!("cargo::rerun-if-changed=build.rs");
}
