"""Tests of dev/remote with stand-ins for ssh and rsync that only write down
how they were called.

    python3 dev/test_remote.py      (also part of `just check`)
"""

import os
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True

HERE = os.path.dirname(os.path.abspath(__file__))
REMOTE = os.path.join(HERE, "remote")

STUB = """#!/bin/sh
printf '%s\\n' "$(basename "$0") $*" >> "$STUB_LOG"
"""


class Remote(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="test-remote.")
        self.addCleanup(shutil.rmtree, self.tmp)
        # The tool finds the repositories in the directory above its own
        # repository: build that shape with a copy of it.
        self.root = os.path.join(self.tmp, "root")
        for repo in ["limen-protocols", "victi-config", "victi-config-try", "victi-shell",
                     "victi-shell-try", "scaena"]:
            os.makedirs(os.path.join(self.root, repo))
        os.makedirs(os.path.join(self.root, "victi-session", "dev"))
        shutil.copy(REMOTE, os.path.join(self.root, "victi-session", "dev", "remote"))
        self.bin = os.path.join(self.tmp, "bin")
        os.makedirs(self.bin)
        for name in ["ssh", "rsync"]:
            path = os.path.join(self.bin, name)
            with open(path, "w") as f:
                f.write(STUB)
            os.chmod(path, 0o755)
        self.log = os.path.join(self.tmp, "log")

    def run_remote(self, *args):
        env = dict(os.environ)
        env.update({
            "PATH": self.bin + os.pathsep + env["PATH"],
            "STUB_LOG": self.log,
            "VICTI_BUILD_HOST": "someone@host",
            "VICTI_BUILD_DIR": "vb",
            "TMPDIR": self.tmp,
        })
        tool = os.path.join(self.root, "victi-session", "dev", "remote")
        subprocess.run(["sh", tool, *args], env=env, check=True)
        with open(self.log) as f:
            return [line.split() for line in f.read().splitlines()]

    def copies(self, calls):
        """(source folder name, destination name) of each rsync."""
        out = []
        for call in calls:
            if call[0] != "rsync":
                continue
            src, dst = call[-2], call[-1]
            out.append((os.path.basename(src.rstrip("/")), dst.split(":", 1)[1].rstrip("/").split("/")[-1]))
        return out

    def test_defaults_copied_with_the_repository(self):
        calls = self.run_remote("victi-shell", "true")
        self.assertEqual(self.copies(calls), [
            ("limen-protocols", "limen-protocols"),
            ("victi-config", "victi-config"),
            ("victi-shell", "victi-shell"),
        ])
        self.assertEqual(calls[-2][0], "ssh")
        self.assertIn("cd vb/victi-shell && true", " ".join(calls[-2]))

    def test_a_worktree_of_a_shared_repository_replaces_main(self):
        calls = self.run_remote("--with", "victi-config-try:victi-config",
                                "victi-shell-try:victi-shell", "cargo", "test")
        self.assertEqual(self.copies(calls), [
            ("limen-protocols", "limen-protocols"),
            ("victi-config-try", "victi-config"),
            ("victi-shell-try", "victi-shell"),
        ])

    def test_the_repository_itself_wins_over_a_with(self):
        calls = self.run_remote("--with", "victi-shell", "victi-shell-try:victi-shell", "true")
        self.assertEqual([c for c in self.copies(calls) if c[1] == "victi-shell"],
                         [("victi-shell-try", "victi-shell")])

    def test_the_same_spec_twice_is_copied_once(self):
        calls = self.run_remote("--with", "victi-config", "--with", "scaena", "victi-shell", "true")
        names = [c[1] for c in self.copies(calls)]
        self.assertEqual(sorted(names), ["limen-protocols", "scaena", "victi-config", "victi-shell"])

    def test_content_decides_and_times_are_not_kept(self):
        calls = self.run_remote("victi-shell", "true")
        for call in calls:
            if call[0] != "rsync":
                continue
            self.assertIn("--checksum", call)
            self.assertIn("--delete", call)
            flags = [a for a in call if a.startswith("-") and not a.startswith("--")]
            for flag in flags:
                if flag in ("-e",):
                    continue
                self.assertNotIn("a", flag, call)
                self.assertNotIn("t", flag, call)


if __name__ == "__main__":
    unittest.main()
