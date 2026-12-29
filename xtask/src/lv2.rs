//! Build one Linux library and verify each processor's public URI.
use airwindows_packaging::{Target, lv2};
use anyhow::{Result, ensure};
use std::{
    env,
    path::Path,
    process::{Command, Stdio},
};

const BUNDLE: &str = "rsAirwindowsPlus.lv2";

fn cargo() -> Command {
    Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

pub(super) fn stage(root: &Path, target: &Path, debug: bool) -> Result<String> {
    let mut build = cargo();
    build
        .args([
            "build",
            "--locked",
            "-p",
            "airwindows-plus-lv2",
            "--lib",
            "--bin",
            "lv2_manifest",
            "--target-dir",
        ])
        .arg(target);
    if !debug {
        build.args(["--profile", "plugin"]);
    }
    ensure!(build.status()?.success(), "LV2 build failed");
    let profile = if debug { "debug" } else { "plugin" };
    let module = target.join(profile).join("libairwindows_plus_lv2.so");
    lv2::stage(&module, root, Target::Native, "rsAirwindowsPlus")?;
    Ok(BUNDLE.to_owned())
}

pub(super) fn verify(out: &Path, profile: &str) -> Result<()> {
    let bundle = out.join("lv2").join(BUNDLE);
    let uris = lv2::uris(&bundle)?;
    ensure!(
        uris.len() == airwindows_plus::entries().len(),
        "wrong LV2 count"
    );
    for entry in airwindows_plus::entries() {
        let desc = entry.descriptor();
        // Saved projects use the original URIs independently of the library name.
        let project = if desc.parent.is_some() {
            "rsAirwindows"
        } else {
            "rsAirwindowsPlus"
        };
        let uri = format!("https://github.com/robhanlon22/{project}#{}", desc.name);
        ensure!(uris.contains(&uri), "missing {uri}");
        ensure!(
            lv2::info(&bundle, &uri)?.contains(&desc.plugin_name()),
            "invalid metadata for {uri}"
        );
    }
    let result = cargo()
        .env_remove("RUST_TEST_NOCAPTURE")
        .env("RSAIRWINDOWS_BUNDLES", out)
        .args([
            "test",
            "--locked",
            "--profile",
            profile,
            "-p",
            "airwindows-plus-lv2",
            "--bin",
            "lv2_manifest",
            "--test",
            "packaged",
            "--",
            "--ignored",
            "--show-output",
        ])
        .stderr(Stdio::inherit())
        .output()?;
    let stdout = String::from_utf8_lossy(&result.stdout);
    print!("{stdout}");
    ensure!(result.status.success(), "LV2 host verification failed");
    for uri in uris {
        let expected = format!("Verified LV2 {uri}");
        ensure!(
            stdout.lines().any(|line| line == expected),
            "missing render for {uri}"
        );
    }
    Ok(())
}
