#!/usr/bin/env python3
"""What `make gates` runs: the gates a branch's diff can break, and nothing else.

Nobody runs a test for what already worked and the change does not touch. CI and the
merge queue still build and test what merges, so a branch that readies red is handed
back like any red pull request. What the plan runs must agree with the whole list
(`make gates ALL=1`) in both directions: no gate skipped that the diff can break, and no
red that CI would not show. This module is the plan alone, a pure function of the
changed paths, the workspace and the sources, so another caller can ask it the same
question; `gate_run.py` runs it.

From the files the branch changes against its merge base with `origin/main`
(committed, edited and new, as `fuzz_gate.changed_paths` reads them):

- **`quick-gates`, always.** Seconds, and the only gates a diff of prose gets.
- **`quick-gates` alone** for a `Makefile` change that moves text only (comments, the
  help after `##`). Any other `Makefile` change falls back.
- **`clippy`** when any `.rs` of the workspace changed: it compiles every crate's
  targets, so a signature change that breaks a dependent's code or tests is caught
  here even though only the changed crates' tests run. A change under `tools/lint`
  alone runs only `tools/lint`'s clippy, the line of the `Makefile`'s recipe that
  names it.
- **The tests of each workspace crate that holds a changed file**, as `make test`
  runs them: the same runs over the whole workspace, in the same parts (the `dev`
  suite in `make test`'s partitions, so no run outgrows one cloud tool call), with
  nextest's `package(...)` filter narrowing which tests *run*, not what is built. A
  `-p <crate>` build is not the configuration `make test` builds: cargo unifies
  features only across the selected packages. The doctests run whole, for the same
  reason. The crate of a path is the deepest member directory `cargo metadata` lists
  above it; the root package holds `src/` and `tests/`, so the integration binary
  runs only when one of those changed, without its GPU tests when the change cannot
  reach them (`gate_readers.skips_gpu`).
- **Markdown that code reads** (`ci.yml`'s `code` filter) runs the tests that read it,
  found in the sources (`gate_readers.py`).
- **`doc`** when any `.rs` of the workspace changed; **`fuzz-check`** when the
  diff matches `ci.yml`'s `fuzz` filter; **`deny`** when `deny.toml` changed.

A change it cannot place falls back to every gate and says so: the `Makefile`, a
workflow or action, `Cargo.lock`, a manifest (it moves features and dependencies
across the graph), a build script, the toolchain or cargo/nextest config, any file
under a `fixtures/` directory (tests of crates its path does not name read them),
Markdown that code reads with no reader found or one in a shared test helper, any
path outside a crate that no rule here names (`engine/`, `games/`: read by many
crates), and a `cargo metadata` that fails. Stdlib only.
"""

from __future__ import annotations

import json
import re
import subprocess
from dataclasses import dataclass, field
from pathlib import Path

import fuzz_gate
import gate_readers

ROOT = fuzz_gate.ROOT
CI = ".github/workflows/ci.yml"
ROOT_PACKAGE = "rusty"
# The root package's own directories; the rest of the root is classed below.
ROOT_DIRS = ("src/", "tests/")
# Unplaceable: (glob, why) — any match runs `make gates` in full.
FALLBACK = [
    ("Makefile", "the gates' own recipes"),
    (".github/workflows/**", "a workflow"),
    (".github/actions/**", "a CI action"),
    ("Cargo.lock", "the lock moves every crate's dependencies"),
    ("**Cargo.toml", "a manifest moves features and dependencies across the graph"),
    ("rust-toolchain.toml", "the toolchain"),
    (".cargo/**", "cargo's config"),
    (".config/**", "nextest's config"),
    ("fixtures/**", "fixtures are read by tests of crates the path does not name"),
    ("**/fixtures/**", "fixtures are read by tests of crates the path does not name"),
]
# Paths whose every gate is in `quick-gates`; `tools/lint`'s `.rs` adds its clippy.
QUICK_ONLY = [".github/scripts/**", "tools/**", ".claude/**", ".githooks/**", "rustfmt.toml", "fuzz/**"]
CLIPPY_ONLY = ["clippy.toml"]
LINT = "tools/lint/"


@dataclass
class Plan:
    """What a diff can break. `fallback` set means every gate, for that reason."""

    fallback: str | None = None
    clippy: bool = False
    lint_clippy: bool = False
    doc: bool = False
    fuzz: bool = False
    deny: bool = False
    code: bool = False  # CI's `code` filter matches: CI builds, tests and denies this diff
    crates: list[str] = field(default_factory=list)  # whose tests run whole
    readers: list[gate_readers.Reader] = field(default_factory=list)  # whose `module` tests run
    why: dict[str, str] = field(default_factory=dict)  # a reader's file → what it reads
    root_skips_gpu: bool = False


def matches(path: str, glob: str) -> bool:
    return fuzz_gate.glob_regex(glob).match(path) is not None


def code_read_markdown(ci_yml: str) -> list[str]:
    """The Markdown globs `ci.yml`'s `code` filter counts as code (its `!` line aside)."""
    return [g for g in fuzz_gate.filter_globs(ci_yml, "code") if not g.startswith("!")]


def ci_builds(paths: list[str], ci_yml: str) -> bool:
    """`ci.yml`'s `code` filter: a non-Markdown path, or Markdown it names."""
    read_md = code_read_markdown(ci_yml)
    return any(not p.endswith(".md") or any(matches(p, g) for g in read_md) for p in paths)


def crate_of(path: str, members: dict[str, str]) -> str | None:
    """The workspace member holding `path` (`members`: directory → name), deepest first."""
    for directory in sorted(members, key=len, reverse=True):
        if directory and path.startswith(directory + "/"):
            return members[directory]
    if path.startswith(ROOT_DIRS):
        return ROOT_PACKAGE
    return None


def text_only_form(makefile: str) -> list[str]:
    """The `Makefile` with its text-only parts removed: comment lines, and the help after
    `##` on a target line (the text before it, right-stripped). A recipe line (a tab
    first), a line continuing a backslash line and a `define` body are never comments;
    a comment ending in a backslash, with the chain of comment lines it continues into,
    is kept whole, since make reads it onto the next line, so a change to any of them is
    kept and compared."""
    out: list[str] = []
    continued = in_define = False  # the previous line ends in a backslash / inside `define`
    for line in makefile.splitlines():
        was_continued, continued = continued, line.endswith("\\")
        if in_define:
            in_define = not re.match(r"endef\b", line)
        elif re.match(r"define\b", line):
            in_define = True
        elif line.startswith("#") and not was_continued and not continued:
            continue
        elif HELP_TARGET.match(line) and "##" in line and not line.endswith("\\"):
            out.append(line.split("##", 1)[0].rstrip())
            continue
        out.append(line)
    return out


HELP_TARGET = re.compile(r"[^\t#=:\s][^=:]*:(?!=)")  # a target line, not `X := …`


def makefile_text_only(old: str | None, new: str | None) -> bool:
    """Whether a `Makefile` change moves text only: the two versions read the same once
    `text_only_form` removes it. An unreadable version (`None`) plans everything."""
    return old is not None and new is not None and text_only_form(old) == text_only_form(new)


def makefile_text_change(paths: list[str]) -> bool:
    """Whether this branch's `Makefile` change is text only, against the merge base with
    `origin/main` (what `fuzz_gate.changed_paths` diffs against). False when it is not
    changed, or either version cannot be read."""
    if "Makefile" not in paths:
        return False
    base = subprocess.run(["git", "merge-base", "origin/main", "HEAD"], cwd=ROOT,
                          capture_output=True, text=True)
    if base.returncode != 0 or not base.stdout.strip():
        return False
    try:
        old = subprocess.run(["git", "show", f"{base.stdout.strip()}:Makefile"], cwd=ROOT,
                             capture_output=True, check=True).stdout.decode()
        new = (ROOT / "Makefile").read_text()
    except (subprocess.CalledProcessError, OSError, UnicodeDecodeError):
        return False
    return makefile_text_only(old, new)


def plan(paths: list[str], members: dict[str, str], ci_yml: str, makefile_text: bool = False,
         sources: dict[str, str] | None = None) -> Plan:
    """Which gates `paths` can break. Needs no git or cargo; `sources` (path → text)
    are read from the checkout when not given, and only if the plan needs them.

    `makefile_text`: the `Makefile`'s change moves text only (`makefile_text_only`). Then it
    plans nothing of its own: `quick-gates` already runs `scripts`, the gate mirror that
    reads the `Makefile`, and no recipe or variable is changed for any other gate to read."""
    out = Plan()
    read_md = code_read_markdown(ci_yml)
    crates: set[str] = set()
    found: set[gate_readers.Reader] = set()
    root_changes: list[str] = []
    loaded = [sources] if sources is not None else []

    def all_sources() -> dict[str, str]:
        if not loaded:
            loaded.append(gate_readers.load(ROOT, members))
        return loaded[0]

    def cannot(path: str, why: str) -> Plan:
        return Plan(fallback=f"the plan cannot place {path}: {why}")

    for path in sorted(paths):
        if path == "Makefile" and makefile_text:
            continue
        why = next((why for glob, why in FALLBACK if matches(path, glob)), None)
        crate = crate_of(path, members)
        if path == "build.rs" or (path.endswith("/build.rs") and path.rsplit("/", 1)[0] in members):
            why = "a build script"
        if why is not None:
            return cannot(path, why)
        if path.endswith(".md"):
            glob = next((g for g in read_md if matches(path, g)), None)
            if glob is None:
                continue
            these = gate_readers.readers(path, glob, members, all_sources())
            helper = next((r.file for r in these if r.helper), None)
            if helper or not these:
                return cannot(path, f"{helper}, a shared test helper, reads it" if helper
                              else "code reads it and no reader is found")
            found.update(these)
            for r in these:
                out.why.setdefault(r.file, path)
            continue
        rust = path.endswith(".rs")
        if crate is not None:
            crates.add(crate)
            out.clippy |= rust
            out.doc |= rust
            if crate == ROOT_PACKAGE:
                root_changes.append(path)
        elif any(matches(path, g) for g in QUICK_ONLY + CLIPPY_ONLY):
            out.clippy |= path in CLIPPY_ONLY
            out.lint_clippy |= rust and path.startswith(LINT)
        elif path == "deny.toml":
            out.deny = True
        else:
            return cannot(path, "no rule names it")
    out.lint_clippy &= not out.clippy  # `make clippy` runs tools/lint's too
    out.fuzz = bool(fuzz_gate.touched(paths, fuzz_gate.filter_globs(ci_yml)))
    out.code = ci_builds(paths, ci_yml)
    out.root_skips_gpu = bool(root_changes) and gate_readers.skips_gpu(root_changes, all_sources())
    out.readers = sorted(found, key=lambda r: r.file)
    out.crates = sorted(crates | {r.crate for r in found if r.module is None})
    return out


def workspace() -> tuple[dict[str, str], int] | str:
    """Member directory → name, and the package count, from `cargo metadata`; or why it failed."""
    run = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"],
                         cwd=ROOT, capture_output=True, text=True)
    if run.returncode != 0:
        last = (run.stderr.strip().splitlines() or ["no output"])[-1]
        return f"cargo metadata failed: {last}"
    members = {}
    for pkg in json.loads(run.stdout)["packages"]:
        directory = Path(pkg["manifest_path"]).parent.relative_to(ROOT).as_posix()
        members["" if directory == "." else directory] = pkg["name"]
    return members, len(members)


def here() -> tuple[Plan, int]:
    """This checkout's plan and its package count."""
    meta = workspace()
    if isinstance(meta, str):
        return Plan(fallback=meta), 0
    paths = fuzz_gate.changed_paths()
    if paths is None:
        return Plan(fallback="git cannot say what the branch changes (no origin/main?)"), meta[1]
    ci_yml = (ROOT / CI).read_text()
    return plan(paths, meta[0], ci_yml, makefile_text_change(paths)), meta[1]
