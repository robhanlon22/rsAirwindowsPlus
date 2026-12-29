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
    process::Command,
};

const FORMATS: &[&str] = &[
    "clap",
    "vst3",
    #[cfg(target_os = "macos")]
    "au",
];

#[derive(Debug)]
struct Options<'a> {
    formats: &'a [&'a str],
    out: PathBuf,
    debug: bool,
}

fn parse<'a>(task: &str, args: &'a [String]) -> Result<(Vec<&'a str>, PathBuf, bool)> {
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
            "--debug" if !debug && task == "package" => debug = true,
            "all" if selection.is_none() => selection = Some(FORMATS.to_vec()),
            format if selection.is_none() && FORMATS.contains(&format) => {
                selection = Some(vec![format])
            }
            _ => anyhow::bail!("unsupported {task} argument {arg:?} on {OS}"),
        }
    }
    Ok((
        selection.unwrap_or_else(|| FORMATS.to_vec()),
        out.unwrap_or_else(|| PathBuf::from("dist")),
        debug,
    ))
}

pub(super) fn run(task: &str, args: &[String]) -> Result<()> {
    let (formats, out, debug) = parse(task, args)?;
    let options = Options {
        formats: &formats,
        out: env::current_dir()?.join(out),
        debug,
    };
    if task == "verify" {
        for format in options.formats {
            let status = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
                .env_remove("RSAIRWINDOWS_TEST_LIBS")
                .env("RSAIRWINDOWS_BUNDLES", &options.out)
                .args([
                    "test",
                    "--locked",
                    "--lib",
                    "-p",
                    "rs-*",
                    "--",
                    "--ignored",
                    "--exact",
                ])
                .arg(format!("native_{format}_matches_kernel"))
                .status()?;
            ensure!(status.success(), "native {format} verification failed");
        }
        return Ok(());
    }
    fs::create_dir_all(&options.out)?;
    for format in options.formats {
        ensure!(
            !options.out.join(format).try_exists()?,
            "{} already exists, select a fresh --out directory",
            options.out.join(format).display()
        );
    }
    for format in options.formats {
        stage(&options, format)?;
    }
    Ok(())
}

fn stage(options: &Options<'_>, format: &str) -> Result<()> {
    let profile = if options.debug { "debug" } else { "plugin" };
    let target =
        env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from("target"), PathBuf::from);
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
    for entry in MANUAL {
        let library = format!("{DLL_PREFIX}rs_{}{DLL_SUFFIX}", entry.module);
        let path = target.join(profile).join(library);
        Target::Native.verify_binary(&path)?;
        files.push(bundle(&path, root, format, entry.metadata)?);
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
                && (file
                    .extension()
                    .is_some_and(|ext| ext == "clap" || ext == "so" || ext == "vst3")))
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
        let version = u32::from(env!("CARGO_PKG_VERSION_MAJOR").parse::<u16>()?) << 16;
        macos::audio_components(
            [(&name, subtype)],
            airwindows_dsp::VENDOR,
            "rsAw",
            version,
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
        env!("CARGO_PKG_VERSION_MAJOR"),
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
