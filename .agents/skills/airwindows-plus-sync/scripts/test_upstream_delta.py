"""Exercise the inventory against isolated repositories with networking disabled."""

import os
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase

from upstream_delta import SUITE, suite_pin

SCRIPT = Path(__file__).with_name("upstream_delta.py").resolve()


class Inventory(TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.port = Path(temp.name) / "plus"
        self.suite = Path(temp.name) / "suite"
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        self.env.update(
            GIT_ALLOW_PROTOCOL="file", GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1"
        )
        for repo in (self.port, self.suite):
            repo.mkdir()
            self.git(repo, "init", "--quiet")
        self.git(self.port, "config", f"url.{self.suite.as_uri()}.insteadOf", SUITE + ".git")
        self.pin = self.commit(self.suite, {"dsp/src/lib.rs": "", "old file.md": "old"})
        source = f"git+{SUITE}?rev={self.pin}#{self.pin}"
        self.manifest = self.port / "Cargo.toml"
        self.lock = self.port / "Cargo.lock"
        self.head = self.commit(
            self.port,
            {
                "Cargo.toml": f"""[workspace.dependencies]
airwindows-plus = {{ path = "processors" }}
airwindows-texture = {{ path = "texture" }}
airwindows-dsp = {{ git = "{SUITE}", rev = "{self.pin}" }}
host = {{ package = "airwindows-host", git = "{SUITE}", rev = "{self.pin}" }}
""",
                "Cargo.lock": "".join(
                    f'[[package]]\nname = "{name}"\n'
                    for name in ("airwindows-plus", "airwindows-plus-lv2", "airwindows-texture")
                )
                + "".join(
                    f'[[package]]\nname = "{name}"\nsource = "{source}"\n'
                    for name in ("airwindows-tables", "airwindows-dsp", "airwindows-host")
                ),
            },
        )

    def git(self, root, *args):
        return subprocess.check_output(["git", *args], cwd=root, env=self.env, text=True).strip()

    def commit(self, repo, files):
        for name, data in files.items():
            path = repo / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(data)
        self.git(repo, "add", ".")
        self.git(
            repo,
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--quiet",
            "--no-gpg-sign",
            "-m",
            "fixture",
        )
        return self.git(repo, "rev-parse", "HEAD")

    def run_tool(self, *args, success=True):
        result = subprocess.run(
            [sys.executable, "-B", SCRIPT, *args],
            cwd=self.port,
            env=self.env,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode == 0, success, result.stderr or result.stdout)
        return result

    def test_real_workspace_and_offline_pin(self):
        self.assertRegex(suite_pin(SCRIPT.parents[4]), r"^[0-9a-f]{40}$")
        self.assertEqual(self.run_tool("--pin").stdout.strip(), self.pin)

    def test_inventory_preserves_refs_index_and_worktree_and_replays_offline(self):
        (self.suite / "old file.md").unlink()
        tip = self.commit(
            self.suite,
            {
                "plugins/clip_only3/src/lib.rs": "",
                "plugins/mackity/src/lib.rs": "",
                "plugins/slew4/src/lib.rs": "",
                "dsp/src/oversampling.rs": "",
                "lv2/core/src/audio.rs": "",
                "vst3/src/lib.rs": "",
                "notes\tfor review.md": "",
            },
        )
        self.git(self.suite, "tag", "upstream-release")
        notes = self.port / "notes"
        notes.write_text("staged")
        self.git(self.port, "add", "notes")
        notes.write_text("local edits")
        index = self.git(self.port, "write-tree")
        refs = self.git(self.port, "show-ref")
        fetch = self.port / ".git/FETCH_HEAD"
        fetch.write_text("previous fetch\n")
        report = self.run_tool("--fetch").stdout
        self.assertIn(f"{self.pin} -> {tip}", report)
        self.assertIn(f"{tip[:7]} fixture", report)
        for path, target in [
            ("plugins/clip_only3", "ClipOnly3Mod"),
            ("plugins/mackity", "Madoggy"),
            ("plugins/slew4", "Slew4Mod"),
            ("vst3", "vst3 adapter"),
        ]:
            self.assertIn(f"'{path}/src/lib.rs'\t{target}", report)
        self.assertIn("'dsp/src/oversampling.rs'\tMadoggy and Slew4Mod", report)
        self.assertIn("'lv2/core/src/audio.rs'\tlv2 adapter", report)
        self.assertIn("D\t'old file.md'", report)
        self.assertIn(r"'notes\tfor review.md'", report)
        self.suite.rename(self.suite.with_name("unavailable"))
        self.assertEqual(self.run_tool("--suite", tip).stdout, report)
        self.assertEqual(self.run_tool("--suite", self.pin, tip).stdout, report)
        self.assertIn("0 changed paths", self.run_tool("--suite", tip, tip).stdout)
        self.assertEqual(self.git(self.port, "show-ref"), refs)
        self.assertEqual(self.git(self.port, "write-tree"), index)
        self.assertEqual(self.git(self.port, "status", "--porcelain"), "AM notes")
        self.assertEqual(notes.read_text(), "local edits")
        self.assertEqual(fetch.read_text(), "previous fetch\n")

    def test_squash_handoff_accepts_only_identical_trees(self):
        self.git(self.suite, "branch", "review", self.pin)
        tree = self.git(self.suite, "rev-parse", "HEAD^{tree}")
        squash = self.git(
            self.suite,
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=test@example.invalid",
            "commit-tree",
            tree,
            "-m",
            "squashed",
        )
        self.git(self.suite, "update-ref", "HEAD", squash)
        refs = self.git(self.port, "show-ref")
        report = self.run_tool("--fetch").stdout
        self.assertIn(f"{self.pin} -> {squash}", report)
        self.assertIn(f"identical Git tree {tree}", report)
        self.assertIn("0 changed paths", report)
        self.assertEqual(self.git(self.port, "show-ref"), refs)
        self.commit(self.suite, {"dsp/src/lib.rs": "different"})
        self.assertIn("does not descend", self.run_tool("--fetch", success=False).stderr)

    def test_reject_wrong_repo_reversed_range_and_invalid_arguments(self):
        tip = self.commit(self.suite, {"manual/readme.md": "new"})
        self.run_tool("--fetch")
        for args in [
            (),
            ("--fetch", "--pin"),
            ("--fetch", "--suite", tip),
            ("--suite", "missing"),
            ("--suite", self.head, self.head),
            ("--suite", tip, self.pin),
            ("--suite", self.pin, tip, tip),
        ]:
            with self.subTest(args=args):
                self.run_tool(*args, success=False)

    def test_reject_mixed_short_and_non_suite_workspace_dependencies(self):
        original = self.manifest.read_text()
        for old, new in [
            (self.pin, "a" * 40),
            (self.pin, "abc1234"),
            (SUITE, "https://example.invalid/fork"),
            ('path = "processors"', f'git = "{SUITE}", rev = "{self.pin}"'),
        ]:
            with self.subTest(value=new):
                self.manifest.write_text(original.replace(old, new, 1))
                self.assertIn("Cargo.toml", self.run_tool("--pin", success=False).stderr)

    def test_reject_stale_transitives_and_missing_aliased_dependencies(self):
        original = self.lock.read_text()
        for part in ("?rev=", "#"):
            self.lock.write_text(original.replace(part + self.pin, part + self.head, 1))
            with self.subTest(part=part):
                self.assertIn("airwindows-tables", self.run_tool("--fetch", success=False).stderr)
        self.lock.write_text(original.rsplit("[[package]]", 1)[0])
        self.assertIn("airwindows-host", self.run_tool("--pin", success=False).stderr)
        self.lock.write_text(
            original.replace(
                'name = "airwindows-plus-lv2"', 'name = "airwindows-plus-lv2"\nsource = "wrong"'
            )
        )
        self.assertIn("airwindows-plus-lv2", self.run_tool("--pin", success=False).stderr)
