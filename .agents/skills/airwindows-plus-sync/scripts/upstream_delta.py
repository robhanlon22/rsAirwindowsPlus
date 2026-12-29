"""Check Plus's shared dependency pins and inventory rsAirwindows without changing the checkout."""

import argparse
import re
import subprocess
import sys
import tomllib
from pathlib import Path

SUITE = "https://github.com/robhanlon22/rsAirwindows"
LOCAL = {
    "airwindows-plus": "processors",
    "airwindows-plus-lv2": "lv2",
    "airwindows-texture": "texture",
}


def suite_pin(root):
    """Require a single full suite revision in the workspace and in every lock resolution."""
    manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    required = set()
    revision = None
    for name, spec in manifest["workspace"]["dependencies"].items():
        if not isinstance(spec, dict):
            spec = {}
        package = spec.get("package", name)
        if not package.startswith("airwindows-") and spec.get("git") != SUITE:
            continue
        required.add(package)
        if package in LOCAL:
            if spec.get("path") != LOCAL[package] or "git" in spec:
                raise ValueError(f"Cargo.toml must use the local {package} crate")
            continue
        rev = spec.get("rev")
        if (
            spec.get("git") != SUITE
            or not isinstance(rev, str)
            or not re.fullmatch("[a-f0-9]{40}", rev)
        ):
            raise ValueError(f"Cargo.toml must pin {name} to a full commit of {SUITE}")
        if revision is not None and rev != revision:
            raise ValueError(f"Cargo.toml pins {name} to {rev}, expected {revision}")
        revision = rev
    if not revision:
        raise ValueError("Cargo.toml has no rsAirwindows dependencies")

    lock = tomllib.loads((root / "Cargo.lock").read_text(encoding="utf-8"))
    expected = f"git+{SUITE}?rev={revision}#{revision}"
    for pkg in lock["package"]:
        name, source = pkg["name"], pkg.get("source", "")
        if name in LOCAL:
            if source:
                raise ValueError(f"Cargo.lock must use the local {name} crate")
        elif (
            name.startswith("airwindows-") or source.startswith(f"git+{SUITE}?")
        ) and source != expected:
            raise ValueError(f"Cargo.lock must resolve {name} to {expected}")
        required.discard(name)
    if required:
        raise ValueError(f"Cargo.lock is missing {', '.join(sorted(required))}")
    return revision


def git(*args):
    return subprocess.check_output(["git", *args]).decode("utf-8", "surrogateescape")


def commit(ref):
    return git("rev-parse", "--verify", "--end-of-options", f"{ref}^{{commit}}").strip()


def fetch(pin):
    # Request exactly the advertised commit without tracking branches, tags or FETCH_HEAD.
    url = SUITE + ".git"
    tip, ref = git("ls-remote", "--exit-code", url, "HEAD").split()
    if ref != "HEAD" or not re.fullmatch("[a-f0-9]{40}", tip):
        raise ValueError(f"Unexpected HEAD for {url}")
    args = ("fetch", "--no-tags", "--no-recurse-submodules", "--no-write-fetch-head", url)
    git(*args, tip)
    # A pinned review commit may be outside the default branch after a squash.
    exists = subprocess.run(["git", "cat-file", "-e", pin], check=False)
    if exists.returncode:
        git(*args, pin)
    return tip


def review(path):
    root = path.split("/", 1)[0]
    if path.startswith(("plugins/clip_only3/", "dsp/src/clip/", "dsp/src/clip.rs")):
        return "ClipOnly3Mod clipping, ceiling and lookahead"
    if path.startswith(("plugins/mackity/", "dsp/src/console/mackity", "dsp/src/console.rs")):
        return "Madoggy input circuits, gain and drive"
    if path.startswith(("plugins/slew4/", "dsp/src/slew.rs")):
        return "Slew4Mod curvature, bandwidth and delay"
    if path.startswith("dsp/src/oversampling"):
        return "Madoggy and Slew4Mod oversampling and latency"
    if root in {"clap", "vst3", "au", "lv2", "host-kit"}:
        return f"{root} adapter, session IDs, control ranges and packaged host tests"
    if root in {"dsp", "processors", "catalog"}:
        return "shared kernels, direct profiles, automation and latency"
    if root in {"manual", "Airwindopedia.txt", "what.txt"} or path.startswith("docs/manual/"):
        return "offline manual and Plus entries in Consolidated"
    if root in {"packaging", "build", "xtask", ".github", "Cargo.toml", "Cargo.lock"}:
        return "dependencies, package checks and releases"
    if root == "validation":
        return "host validation and regression fixtures"
    return "inspect for effects on Plus, documentation and credits"


def inventory(before, after):
    for revision in (before, after):
        if not git("ls-tree", "--name-only", revision, "--", "dsp/src/lib.rs"):
            raise ValueError(
                f"Missing dsp/src/lib.rs in {revision}. Check the rsAirwindows revision."
            )
    print(f"{SUITE} {before} -> {after}")
    ancestry = subprocess.run(["git", "merge-base", "--is-ancestor", before, after], check=False)
    if ancestry.returncode == 1:
        old, new = git("rev-parse", f"{before}^{{tree}}", f"{after}^{{tree}}").split()
        if old != new:
            raise ValueError("The rsAirwindows candidate does not descend from the baseline")
        print(f"Different history, identical Git tree {old}. Check for a squash merge.")
    else:
        ancestry.check_returncode()
        print(git("log", "--reverse", "--format=%h %s", f"{before}..{after}", "--"), end="")
    raw = git(
        "diff",
        "--no-renames",
        "--no-ext-diff",
        "--no-textconv",
        "--ignore-submodules=none",
        "--name-status",
        "-z",
        before,
        after,
        "--",
    )
    fields = raw.removesuffix("\0").split("\0") if raw else []
    print("Change\tUpstream path\tReview in rsAirwindowsPlus")
    for action, path in zip(fields[::2], fields[1::2], strict=True):
        print(action, repr(path), review(path), sep="\t")
    count = len(fields) // 2
    print(f"{count} changed path{'s' if count != 1 else ''}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument(
        "--pin", action="store_true", help="print the validated local suite revision"
    )
    modes.add_argument(
        "--fetch", action="store_true", help="compare the pin with the public suite HEAD"
    )
    modes.add_argument("--suite", nargs="+", metavar="REV", help="compare local [BASE] TIP")
    args = parser.parse_args()
    if args.suite and len(args.suite) > 2:
        parser.error("--suite expects [BASE] TIP")
    pin = suite_pin(Path.cwd())
    if args.pin:
        print(pin)
        return
    refs = [fetch(pin)] if args.fetch else args.suite
    inventory(commit(refs[0] if len(refs) == 2 else pin), commit(refs[-1]))


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.exit(error.returncode)
    except (KeyError, OSError, ValueError) as error:
        sys.exit(str(error))
