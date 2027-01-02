#!/usr/bin/env python3
"""#3411: `make test-gpu` gives a hardware run the tests' own shader cache, and lavapipe's none."""

from __future__ import annotations

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

from bench import shader_cache

ROOT = Path(__file__).resolve().parents[4]
PREFIX = "__GL_SHADER_DISK_CACHE"


def run(adapter: str, cache_home: str) -> dict[str, str]:
    """The `__GL_` variables `make test-gpu`'s test command sees, with `env` standing in for nextest."""
    env = {k: v for k, v in os.environ.items() if not k.startswith((PREFIX, "MAKE", "MFLAGS"))}
    env["XDG_CACHE_HOME"] = cache_home
    out = subprocess.run(
        ["make", "-s", "--no-print-directory", "test-gpu", f"ADAPTER={adapter}", "PR=", "PRS=", "POST=",
         "TEST=sh -c env"], cwd=ROOT, env=env, capture_output=True, text=True, check=True).stdout
    assert f"WGPU_ADAPTER_NAME={adapter}\n" in out, out
    return dict(line.split("=", 1) for line in out.splitlines() if line.startswith(PREFIX))


class MakeTestGpu(unittest.TestCase):
    def test_a_hardware_run_has_the_variables_and_lavapipes_has_none(self):
        with tempfile.TemporaryDirectory() as home:
            folder = Path(home, "rusty", "gpu-test-shaders")
            for adapter in ("llvmpipe", "lavapipe"):
                self.assertEqual(run(adapter, home), {})
            self.assertFalse(folder.exists())
            for adapter in ("nvidia", ""):
                self.assertEqual(run(adapter, home), {
                    PREFIX: "1", f"{PREFIX}_PATH": str(folder),
                    f"{PREFIX}_SIZE": "4000000000", f"{PREFIX}_SKIP_CLEANUP": "1"})
            self.assertTrue(folder.is_dir())


class Folder(unittest.TestCase):
    def test_it_is_emptied_past_its_size_and_kept_up_to_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp, "shaders")
            entry = path / "GLCache" / "entry"
            entry.parent.mkdir(parents=True)
            entry.write_bytes(b"x" * 100)
            shader_cache.prepare(path, size=100)
            self.assertTrue(entry.exists())
            shader_cache.prepare(path, size=99)
            self.assertEqual(list(path.iterdir()), [])

    def test_it_follows_xdg_then_home(self):
        tail = ("rusty", "gpu-test-shaders")
        self.assertEqual(shader_cache.folder({"HOME": "/h", "XDG_CACHE_HOME": ""}), Path("/h/.cache", *tail))
        self.assertEqual(shader_cache.folder({"HOME": "/h", "XDG_CACHE_HOME": "/x"}), Path("/x", *tail))
        self.assertIsNone(shader_cache.folder({}))


if __name__ == "__main__":
    unittest.main()
