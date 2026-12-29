//! Stage our plug-ins in a fresh directory, outside host search paths.
use airwindows_packaging::{Target, archive, copy, notices};
use airwindows_plus::MANUAL;
use anyhow::{Context, Result, ensure};
use std::{
    env::{
        self,
        consts::{DLL_PREFIX, DLL_SUFFIX, OS},
    },
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const FORMATS: &[&str] = &[
    "clap",
    "vst3",
    #[cfg(target_os = "macos")]
    "au",
    #[cfg(target_os = "linux")]
    "lv2",
];

#[derive(Debug)]
struct Options<'a> {
    formats: Vec<&'a str>,
    out: PathBuf,
    debug: bool,
}

fn parse<'a>(task: &str, args: &'a [String]) -> Result<Options<'a>> {
    let mut selection = None;
    let mut out = None;
    let mut debug = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--out" if out.is_none() => {
                let path = it.next().context("expected a directory after --out")?;
                ensure!(
                    !path.is_empty() && !path.starts_with('-'),
                    "expected a directory after --out"
                );
                out = Some(PathBuf::from(path));
            }
            "--debug" if !debug => debug = true,
            "all" if selection.is_none() => selection = Some(FORMATS.to_vec()),
            format if selection.is_none() && FORMATS.contains(&format) => {
                selection = Some(vec![format]);
            }
            _ => anyhow::bail!("unsupported {task} argument {arg:?} on {OS}"),
        }
    }
    Ok(Options {
        formats: selection.unwrap_or_else(|| FORMATS.to_vec()),
        out: env::current_dir()?.join(out.unwrap_or_else(|| PathBuf::from("dist"))),
        debug,
    })
}

fn verify(format: &str, out: &Path, profile: &str) -> Result<()> {
    #[cfg(target_os = "linux")]
    if format == "lv2" {
        return crate::lv2::verify(out, profile);
    }
    let result = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .env_remove("RUST_TEST_NOCAPTURE")
        .env_remove("RSAIRWINDOWS_TEST_LIBS")
        .env("RSAIRWINDOWS_BUNDLES", out)
        .args([
            "test",
            "--locked",
            "--profile",
            profile,
            "--no-fail-fast",
            "--lib",
            "-p",
            "rs-*",
            "--",
            "--ignored",
            "--exact",
            "--show-output",
        ])
        .arg(format!("native_{format}_matches_kernel"))
        .stderr(Stdio::inherit())
        .output()?;
    let stdout = String::from_utf8_lossy(&result.stdout);
    print!("{stdout}");
    ensure!(
        result.status.success(),
        "native {format} verification failed"
    );
    // cargo test exits successfully when a filter matches zero tests.
    for entry in MANUAL {
        let package = entry.module.replace('_', "-");
        let plugin = entry.metadata.plugin_name();
        let expected = format!("Verified bundle rs-{package} {format} {plugin}");
        ensure!(
            stdout.lines().any(|line| line == expected),
            "missing test for {plugin} {format}"
        );
    }
    Ok(())
}

pub(super) fn run(task: &str, args: &[String]) -> Result<()> {
    let options = parse(task, args)?;
    if task == "verify" {
        // Bitwise comparisons must use an optimized kernel for release bundles.
        let profile = if options.debug { "test" } else { "release" };
        for format in &options.formats {
            verify(format, &options.out, profile)?;
        }
        return Ok(());
    }
    fs::create_dir_all(&options.out)?;
    for format in &options.formats {
        ensure!(
            !options.out.join(format).try_exists()?,
            "{} already exists, select a fresh --out directory",
            options.out.join(format).display()
        );
    }
    for format in &options.formats {
        stage(&options, format)?;
    }
    Ok(())
}

fn stage(options: &Options<'_>, format: &str) -> Result<()> {
    let profile = if options.debug { "debug" } else { "plugin" };
    let target =
        env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from("target"), PathBuf::from);
    let temp = tempfile::tempdir_in(&options.out)?;
    let root = temp.path();
    notices(Path::new("."), root)?;
    copy(Path::new("INSTALL.txt"), root.join("INSTALL.txt"))?;
    let mut files = vec![
        "LICENSE".to_owned(),
        "THIRD_PARTY.md".to_owned(),
        "DEPENDENCIES.txt".to_owned(),
        "INSTALL.txt".to_owned(),
    ];
    match format {
        #[cfg(target_os = "linux")]
        "lv2" => files.push(crate::lv2::stage(root, &target, options.debug)?),
        _ => {
            let mut build = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
            build
                .args([
                    "build",
                    "--locked",
                    "--lib",
                    "-p",
                    "rs-*",
                    "--features",
                    format,
                    "--target-dir",
                ])
                .arg(&target);
            if !options.debug {
                build.args(["--profile", profile]);
            }
            ensure!(build.status()?.success(), "native {format} build failed");
            for entry in MANUAL {
                let library = format!("{DLL_PREFIX}rs_{}{DLL_SUFFIX}", entry.module);
                let path = target.join(profile).join(library);
                Target::Native.verify_binary(&path)?;
                files.push(bundle(&path, root, format, entry.metadata)?);
            }
        }
    }
    let name = format!(
        "rsAirwindowsPlus-{}-{OS}-{}-{format}",
        env!("CARGO_PKG_VERSION_MAJOR"),
        Target::Native.arch()
    );
    let dest = options.out.join(format!("{name}.zip"));
    ensure!(!dest.try_exists()?, "{} already exists", dest.display());
    let members = files.iter().map(String::as_str).collect::<Vec<_>>();
    archive::write(root, &dest, &name, &members, |file| {
        file.parent().is_some_and(|dir| dir.ends_with("MacOS"))
            || (!cfg!(target_os = "macos")
                && file
                    .extension()
                    .is_some_and(|ext| ext == "clap" || ext == "so" || ext == "vst3"))
    })?;
    fs::rename(root, options.out.join(format))?;
    println!("Built {} processors in {}", MANUAL.len(), dest.display());
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn bundle(
    binary: &Path,
    root: &Path,
    format: &str,
    meta: &airwindows_dsp::Metadata,
) -> Result<String> {
    let name = meta.plugin_name();
    let path = if format == "clap" {
        PathBuf::from(format!("{name}.clap"))
    } else {
        Target::Native.vst3_path(&name)?
    };
    copy(binary, root.join(path))?;
    Ok(format!("{name}.{format}"))
}

#[cfg(target_os = "macos")]
fn bundle(
    binary: &Path,
    root: &Path,
    format: &str,
    meta: &airwindows_dsp::Metadata,
) -> Result<String> {
    use airwindows_packaging::macos;
    let name = meta.plugin_name();
    let extension = if format == "au" { "component" } else { format };
    let file = format!("{name}.{extension}");
    let bundle = root.join(&file);
    let contents = bundle.join("Contents");
    let executable = contents.join("MacOS").join(&name);
    copy(binary, &executable)?;
    copy(Path::new("LICENSE"), contents.join("Resources/LICENSE"))?;
    let extra = if format == "au" {
        let subtype = meta
            .au_subtype()
            .map(char::from)
            .into_iter()
            .collect::<String>();
        macos::audio_components(
            [(&name, subtype)],
            airwindows_dsp::VENDOR,
            "rsAw",
            meta.au_version,
            "rsAirwindowsFactory",
        )
    } else {
        String::new()
    };
    let xml = macos::manifest(
        &name,
        &format!("{}.{format}", meta.id()),
        "BNDL",
        env!("CARGO_PKG_VERSION"),
        meta.version,
        &extra,
    );
    let plist = contents.join("Info.plist");
    fs::write(&plist, xml)?;
    macos::run(Command::new("/usr/bin/plutil").arg("-lint").arg(&plist))?;
    macos::run(
        Command::new("/usr/bin/install_name_tool")
            .arg("-id")
            .arg(format!("@rpath/{file}/Contents/MacOS/{name}"))
            .arg(&executable),
    )?;
    macos::run(Command::new("/usr/bin/strip").arg("-x").arg(&executable))?;
    macos::sign(&bundle, None)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::{FORMATS, parse};

    #[test]
    fn default_and_selected_formats() -> anyhow::Result<()> {
        assert_eq!(parse("package", &[])?.formats, FORMATS);
        let args = ["--out", "my test", "vst3", "--debug"].map(str::to_owned);
        let options = parse("package", &args)?;
        assert_eq!(options.formats, ["vst3"]);
        assert!(options.debug);
        assert!(parse("verify", &args)?.debug);
        assert!(!parse("verify", &[])?.debug);
        assert!(options.out.ends_with("my test"));
        Ok(())
    }

    #[test]
    fn reject_ambiguous_or_unknown_packages() {
        for args in [
            "--out",
            "--out --debug",
            "vst3 clap",
            "vst",
            "--debug --debug",
            "all clap",
        ] {
            let args: Vec<_> = args.split(' ').map(str::to_owned).collect();
            assert!(parse("package", &args).is_err());
        }
    }
}
