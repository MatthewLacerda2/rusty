#!/usr/bin/env python3
"""When the tooling's own tests (`make scripts`) run, for the gate plan (#3372).

They took 191 s of every branch's gates, and 40 of 60 merged pull requests changed nothing
they read. So they are placed like any test, by what the diff touches ([`why`]):

- **the tooling** ([`OWN`]): what they test, and the docs and settings they read;
- **a file a test says it reads**, in its own source, as the engine's tests say what they
  guard: `# reads: engine/icon/, Cargo.toml` (files, or folders by their closing slash);
- **an engine source a test of today's repository names** ([`named`]): a test that plans
  over the checkout (it loads the sources, [`TODAY`]) asserts on the files it spells out;
- **a `#[serde(default = "...")]` that came, went or moved** ([`defaults_moved`]):
  `.cargo/mutants.toml` lists those functions, and a test holds it to every crate's sources.

**The list is held, not trusted**: `run_tests.py` watches every file a test opens, and fails
the run when one is a file this module would not place ([`unplaced`]). The sweeps over the
whole tree are the exception ([`SWEEPS`], each with its reason), since a test that reads
every source would run for every change. What a sweep alone would see, the full run of
`main` does (`make full-run`), which always runs these tests.
"""

from __future__ import annotations

import ast
import re
from functools import lru_cache
from pathlib import Path

import fuzz_gate
import gate_config

ROOT = fuzz_gate.ROOT
OWN = (".github/", ".githooks/", ".claude/", "Makefile", "tools/", "docs/linting.md")
#: Where the tests are, and the folder each suite's modules are imported from.
SUITES = (".github/scripts", "tools/launcher", "tools/breaker")
READS = re.compile(r"^[ \t]*# reads:(.*)$", re.M)
#: What says a test plans over today's repository, and the engine's sources it may name.
TODAY = re.compile(r"\btest_workspace\b|\bgate_(?:readers|content|shaders)\.load\(|\bgate_plan\.(?:metadata|here)\(|\bci_plan\.decide\(")
SOURCE = re.compile(r"(?:crates|engine|games|src|tests)/[\w./-]+\.(?:rs|wgsl|lua|json)")
#: The functions that read a whole tree of sources, and why no file they open is placed.
SWEEPS = {
    ("gate_readers.py", "load"): "the plan's picture of the workspace: a test names the files it asserts on",
    ("gate_content.py", "load"): "the same, of the engine's content and the games' scripts",
    ("gate_shaders.py", "load"): "the same, of the shaders",
    ("gate_manifest.py", "workspace"): "every manifest: a changed one runs its crate, or every gate",
    ("test_workspace.py", "<module>"): "the crates' names, from their manifests",
    ("mutants_serde_defaults.py", "defaults"): "a default that moves is placed by `defaults_moved`",
}
DEFAULT = re.compile(r'#\[serde\((?:[^\]]*?\W)?default\s*=\s*"([A-Za-z_][\w:]*)"', re.S)
MUTANTS = ".cargo/mutants.toml"
SKIPPED = re.compile(r"'\^(\S+?):\\d\+:\\d\+: replace \(([\w|]+)\)")


@lru_cache(maxsize=None)
def load(root: Path = ROOT) -> dict[str, str]:
    """Every test file of the tooling, path → text."""
    found = (f for suite in SUITES for f in sorted((root / suite / "tests").rglob("*.py")))
    return {f.relative_to(root).as_posix(): f.read_text(encoding="utf-8") for f in found}


def declared(tests: dict[str, str]) -> dict[str, str]:
    """Each path a `# reads:` line names, and the test that says so."""
    return {p.strip(): file for file, text in tests.items()
            for line in READS.findall(text) for p in line.split(",") if p.strip()}


@lru_cache(maxsize=None)
def literals(text: str) -> frozenset[str]:
    return frozenset(n.value for n in ast.walk(ast.parse(text))
                     if isinstance(n, ast.Constant) and isinstance(n.value, str) and SOURCE.fullmatch(n.value))


def named(tests: dict[str, str]) -> dict[str, str]:
    """Each engine source a test of today's repository names, and the test."""
    return {path: file for file, text in tests.items() if TODAY.search(text) for path in literals(text)}


class Placing:
    """What runs the tooling's tests, from a path's name alone; the tests are read once."""

    def __init__(self, tests: dict[str, str]):
        self.declared, self.named = declared(tests), named(tests)

    def why(self, path: str) -> str | None:
        if path.startswith(OWN):
            return path
        for read, file in self.declared.items():
            if path == read or read.endswith("/") and path.startswith(read):
                return f"{path}, which {file} reads"
        return f"{path}, which {self.named[path]} names" if path in self.named else None


def why(paths: list[str], tests: dict[str, str], moved: set[str] | None = None) -> str | None:
    """Why `paths` run the tooling's tests, or `None`. `moved`: the sources [`changes`] found."""
    placing = Placing(tests)
    found = [f"{p} moves a serde default, which {MUTANTS} lists" for p in sorted(moved or ())]
    return next((w for w in map(placing.why, sorted(paths)) if w), None) or next(iter(found), None)


def defaults_moved(path: str, old: str | None, new: str | None, mutants: str) -> bool:
    """Whether a source's two sides name other serde default functions, or the new one lacks a
    function `.cargo/mutants.toml` says it holds."""
    if sorted(DEFAULT.findall(old or "")) != sorted(DEFAULT.findall(new or "")):
        return True
    listed = {file.replace("\\", ""): names.split("|") for file, names in SKIPPED.findall(mutants)}
    return any(f"fn {name}()" not in (new or "") for name in listed.get(path, []))


def changes(paths: list[str], against: str | None = None, root: Path = ROOT) -> set[str]:
    """The changed sources of `paths` whose serde defaults moved (`gate_config.sides`)."""
    sources = [p for p in paths if p.startswith("crates/") and p.endswith(".rs")]
    config = root / MUTANTS
    mutants = config.read_text(encoding="utf-8") if sources and config.is_file() else ""
    return {p for p in sources if defaults_moved(p, *gate_config.sides(p, against, root), mutants)}


def unplaced(opened: set[str], tests: dict[str, str]) -> list[str]:
    """The files a test opened that no rule here places."""
    placing = Placing(tests)
    return sorted(p for p in opened if placing.why(p) is None)
