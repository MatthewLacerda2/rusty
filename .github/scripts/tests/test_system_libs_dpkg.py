#!/usr/bin/env python3
"""`system-libs/install.sh` against real dpkg, where the container has it.

`test_system_libs.py` fakes dpkg, so it cannot see what dpkg refuses. A cache
entry can hold an upgrade of a package the runner image already has, whose new
version `Breaks` the old one of a sibling (ALSA's `libasound2-data` over
`libasound2t64`): plain `dpkg -i` refuses it and leaves the sibling unpacked but
unconfigured, and apt then refuses to download anything over the broken state.

Three tiny packages are built with `dpkg-deb` and installed into a throwaway
`--root`, unprivileged: `tdata` 1.1 breaks `tlib` << 1.1, `tlib` depends on
`tdata`, and `tdev` on `tlib` of its own version. dpkg runs for real; `apt-get`
is a fake whose "mirror" is a directory of the 1.1 `.deb`s and which, as apt
does, refuses `--download-only` while dpkg reports a half-done install.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

INSTALL = Path(__file__).resolve().parents[2] / "actions" / "system-libs" / "install.sh"
DPKG, DPKG_QUERY, DPKG_DEB = (shutil.which(t) for t in ("dpkg", "dpkg-query", "dpkg-deb"))
PACKAGES = {"tdata": "Breaks: tlib (<< {v})", "tlib": "Depends: tdata (>= {v})", "tdev": "Depends: tlib (= {v})"}

FAKES = {
    "sudo": 'exec "$@"\n',
    "timeout": 'shift; exec "$@"\n',
    "sleep": "true\n",
    "dpkg": 'exec "$REAL_DPKG" --root="$ROOT" --force-not-root --log=/dev/null "$@"\n',
    "dpkg-query": 'exec "$REAL_DPKG_QUERY" --root="$ROOT" "$@"\n',
    "apt-get": r"""echo "apt-get $*" >> "$LOG"
dir=$(printf '%s\n' "$@" | sed -n 's/^Dir::Cache::archives=//p')
case " $* " in
  *" --fix-broken "*) exec dpkg --auto-deconfigure -i "$MIRROR"/*.deb;;
  *" --download-only "*)
    if [ -n "$(dpkg --audit)" ]; then echo "E: Unmet dependencies. Try 'apt --fix-broken install'"; exit 100; fi
    cp "$MIRROR"/*.deb "$dir"/;;
  *" --no-download "*) exec dpkg --auto-deconfigure -i "$dir"/*.deb;;
esac
""",
}


def build(out: Path, version: str) -> None:
    """One `.deb` per package at `version`, into `out`."""
    out.mkdir(parents=True, exist_ok=True)
    for name, relation in PACKAGES.items():
        tree = out / f"{name}-tree"
        (tree / "DEBIAN").mkdir(parents=True)
        (tree / "usr" / "share" / "doc" / name).mkdir(parents=True)
        (tree / "usr" / "share" / "doc" / name / "version").write_text(version)
        (tree / "DEBIAN" / "control").write_text(
            f"Package: {name}\nVersion: {version}\nArchitecture: all\nMaintainer: t <t@t>\n"
            f"Description: test\n{relation.format(v=version)}\n")
        subprocess.run([DPKG_DEB, "-Zgzip", "--root-owner-group", "-b", str(tree), str(out / f"{name}_{version}_all.deb")],
                       check=True, capture_output=True)
        shutil.rmtree(tree)


@unittest.skipUnless(DPKG and DPKG_QUERY and DPKG_DEB, "needs dpkg")
class RealDpkg(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        for sub in ("root/var/lib/dpkg/info", "root/var/lib/dpkg/updates", "bin", "archive"):
            (self.root / sub).mkdir(parents=True)
        (self.root / "root/var/lib/dpkg/status").touch()
        for name, body in FAKES.items():
            (self.root / "bin" / name).write_text("#!/usr/bin/env bash\n" + body)
            (self.root / "bin" / name).chmod(0o755)
        self.env = {**os.environ, "PATH": f"{self.root / 'bin'}:{os.environ['PATH']}", "ROOT": str(self.root / "root"),
                    "REAL_DPKG": DPKG, "REAL_DPKG_QUERY": DPKG_QUERY, "LOG": str(self.root / "log"),
                    "MIRROR": str(self.root / "mirror"), "ATTEMPTS": "1", "APT_SOURCES": "", "HOME": str(self.root)}
        build(self.root / "old", "1.0")
        build(self.root / "mirror", "1.1")
        self.dpkg("-i", *map(str, sorted((self.root / "old").glob("*.deb"))))

    def dpkg(self, *args: str) -> str:
        return subprocess.run(["dpkg", *args], env=self.env, check=True, capture_output=True, text=True).stdout

    def run_install(self) -> tuple[int, str]:
        done = subprocess.run([str(INSTALL), str(self.root / "archive"), "true", *PACKAGES], env=self.env,
                              capture_output=True, text=True, check=False)
        return done.returncode, done.stdout + done.stderr

    def assert_upgraded(self, out: str) -> None:
        for name in PACKAGES:
            self.assertEqual(self.dpkg("-s", name).count("Version: 1.1"), 1, out)
        self.assertEqual(self.dpkg("--audit"), "", "nothing left half-installed")

    def test_a_hit_that_upgrades_past_a_breaks_installs_offline(self):
        for deb in (self.root / "mirror").glob("*.deb"):
            shutil.copy(deb, self.root / "archive")
        status, out = self.run_install()
        self.assertEqual(status, 0, out)
        self.assertFalse((self.root / "log").exists(), "no apt-get call on a hit")
        self.assert_upgraded(out)

    def test_a_cache_install_that_fails_half_way_is_repaired_from_the_mirror(self):
        # `tdata`'s file is truncated: dpkg unpacks `tlib` and `tdev` 1.1 and cannot configure them.
        for deb in (self.root / "mirror").glob("*.deb"):
            shutil.copy(deb, self.root / "archive")
        corrupt = next((self.root / "archive").glob("tdata_*.deb"))
        corrupt.write_bytes(corrupt.read_bytes()[:100])
        status, out = self.run_install()
        self.assertEqual(status, 0, out)
        self.assertIn("did not install", out)
        log = (self.root / "log").read_text()
        self.assertLess(log.index("--fix-broken"), log.index("--download-only"), "repair, then download")
        self.assert_upgraded(out)


if __name__ == "__main__":
    unittest.main()
