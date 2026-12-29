//! Developer checks and first-parent source releases.
#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
mod lv2;
mod package;

use anyhow::{Context, Result, bail, ensure};
use std::{env, path::Path, process::Command};

fn cargo(args: &[&str]) -> Result<()> {
    let status = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(args)
        .status()?;
    ensure!(status.success(), "cargo {args:?} failed with {status}");
    Ok(())
}

const USAGE: &str = "cargo xtask check
cargo xtask test
cargo xtask package [all|clap|vst3|au|lv2] [--debug] [--out DIRECTORY]
cargo xtask verify [all|clap|vst3|au|lv2] [--debug] [--out DIRECTORY]
cargo xtask release [--stamp|--publish]";

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("workspace root")?;
    env::set_current_dir(root)?;
    let mut args = env::args().skip(1);
    let task = args.next();
    let args: Vec<_> = args.collect();
    match task.as_deref() {
        None | Some("--help" | "-h") => {
            println!("{USAGE}");
            Ok(())
        }
        Some("check") if args.is_empty() => {
            cargo(&["fmt", "--all", "--check"])?;
            cargo(&[
                "clippy",
                "--locked",
                "--workspace",
                "--all-targets",
                "--all-features",
                "--",
                "-D",
                "warnings",
            ])
        }
        Some("test") if args.is_empty() => {
            cargo(&["test", "--locked", "--workspace", "--all-features"])
        }
        Some(task @ ("package" | "verify")) => package::run(task, &args),
        Some("release") => Ok(airwindows_build::Release::parse(&args)?.run("rsAirwindowsPlus")?),
        _ => bail!("{USAGE}"),
    }
}
