#!/usr/bin/env python3
"""What `make gates` runs: the gates a branch's diff can break, and nothing else.

Nobody runs a test for what already worked and the change does not touch. CI asks this
module too, before what merges merges, so a branch that readies red is handed back like
any red pull request. What the plan runs must agree with the whole list
(`make gates ALL=1`) in both directions: no gate skipped that the diff can break, and no
red that CI would not show. This module is the plan alone, a pure function of the
changed paths, the workspace and the sources, so another caller can ask it the same
question; `gate_run.py` runs it.

From the files the branch changes against its merge base with `origin/main`
(committed, edited and new, as `fuzz_gate.changed_paths` reads them):

- **`quick-gates`, always.** Seconds, and the only gates a diff of prose gets.
- **`scripts`**, the tooling's own tests, when the diff touches the tooling or a file one of
  them reads (`gate_scripts.py`).
- **`quick-gates` and `scripts`** for a `Makefile` change that moves text only (comments, the
  help after `##`). Any other `Makefile` change falls back.
- **Nothing for `.config/nextest.toml`** when only the filter of its printed list
  (`success-output`) or a comment moved (`gate_config.py`); the plan says so.
- **A `Cargo.toml`** by what both sides parse to (`gate_manifest.py`): a comment or a
  reordering adds nothing; a member's own dependencies or features run that crate's tests and
  its dependents', with `clippy` and `doc`; in the root's, a member's own profile table whose
  `opt-level` or `debug` differ runs that member's tests, with the same two. Any other manifest
  change falls back.
- **Nothing of its own for a script of the plan's** (`ci_plan.py`, `gate_*.py`,
  `fuzz_gate.py`) whose code is what it was: only comments, docstrings or layout moved
  (`gate_code.py`), so it is placed as any other script. Any other change to one falls back.
- **`quick-gates` alone** for the root `.gitignore`: of the gates only `tools/lint` reads
  it, and `quick-gates` runs that.
- **`clippy`** when any `.rs` of the workspace changed: it compiles every crate's
  targets, so a signature change that breaks a dependent's code or tests is caught
  here even though only the changed crates' tests run. A change under `tools/lint`
  alone runs only `tools/lint`'s clippy, the line of the `Makefile`'s recipe that
  names it.
- **The tests a changed file can break, by module** (`gate_modules.py`): those of its own
  module folder and of the files that name what it exports, in any crate. A crate whose
  tests take under a minute runs whole. A file everything goes through (a crate root, a
  name most of the workspace says) runs its own and a few whole-frame tests, the smoke
  set. They run as `make test` runs them: the same runs over the whole workspace, in the
  same parts, with nextest's filter narrowing which tests *run*, not what is built. A
  `-p <crate>` build is not the configuration `make test` builds: cargo unifies features
  only across the selected packages. The doctests run, whole, when a crate does: none is
  in a crate whose tests are narrowed. The crate of a path is the deepest member directory
  `cargo metadata` lists above it.
- **A shader** by the pipelines built from it (`gate_shaders.py`); **a test game, a test of
  the root package** (`games/`, `tests/`) by what `gate_content.py` finds.
- **The engine's content files** (`engine/textures/` and its siblings) by their readers
  (`gate_content.content`); one nothing names, the smoke set.
- **Markdown that code reads** (`ci.yml`'s `code` filter), and a file beside a crate's
  sources, runs the tests that read it, found in the sources (`gate_readers.py`).
- **A test that reaches a changed type only through a Lua call** (`gate_lua.py`) runs too.
- **A `.rs` a test of the root package guards** (its `//! guards:` line, for a list or
  shape of another crate's) runs that test's module too.
- **`doc`** when any `.rs` of the workspace changed; **`fuzz-check`** when the
  diff matches `ci.yml`'s `fuzz` filter; **`deny`** when `deny.toml` changed.

A change it cannot place falls back to every gate and says so: the `Makefile`, a
workflow or action, `Cargo.lock`, a manifest `gate_manifest.py` cannot narrow (it moves
features and dependencies across the graph), a build script, the toolchain or cargo/nextest config, any file
under a `fixtures/` directory (tests of crates its path does not name read them),
Markdown that code reads with no reader found or one in a shared test helper, any
path outside a crate that no rule here names (a new folder of `engine/`), a tooling file a Rust test runs or reads, a change to the plan's own code, and a
`cargo metadata` that fails.

**One plan, every caller**: a coder's `make gates`, CI and the queue (`ci_plan.py`) and
`make test-gpu PR=` (`bench/gpu_plan.py`) run what this says and no more. What it misses,
the full run of `main` finds at the end of the batch (`make full-run`), so no full run is added
before a merge (#3266). It is a union over the paths: a train's holds each member's.
Stdlib only.
"""

from __future__ import annotations

import json
import re
import subprocess
from dataclasses import dataclass, field
from pathlib import Path

import fuzz_gate
import gate_code
import gate_config
import gate_content
import gate_lua
import gate_manifest
import gate_modules
import gate_names
import gate_readers
import gate_scripts
import gate_shaders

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
    (".cargo/config*", "cargo's config"),
    (".config/**", "nextest's config"),
    ("fixtures/**", "fixtures are read by tests of crates the path does not name"),
    ("**/fixtures/**", "fixtures are read by tests of crates the path does not name"),
    # What Rust tests read of the paths `QUICK_ONLY` holds (`test_workspace.py` finds them).
    ("fuzz/corpus/**", "Rust tests load the fuzz corpus"),
    (".github/scripts/taa-quality.py", "tests/gpu/taa_quality.rs runs it"),
    (".github/scripts/taaquality/**", "tests/gpu/taa_quality.rs runs it"),
    *((glob, "it decides what runs") for glob in gate_code.SCRIPTS),
]
#: A fixture no test reads: `make library-previews` alone runs it (`test_engine_content.py`
#: holds that no source names it).
UNREAD_FIXTURES = "tests/fixtures/project/scenarios/library/**"
# Paths whose every gate is in `quick-gates` or `scripts`; `tools/lint`'s `.rs` adds its clippy.
QUICK_ONLY = [".cargo/mutants.toml", ".github/scripts/**", "tools/**", ".claude/**", ".githooks/**", ".gitignore", "rustfmt.toml", "fuzz/**"]
CLIPPY_ONLY = ["clippy.toml"]
LINT = "tools/lint/"


@dataclass
class Plan:
    """What a diff can break. `fallback` set means every gate, for that reason."""

    fallback: str | None = None
    let_through: str | None = None  # why a path that would run everything does not
    clippy: bool = False
    lint_clippy: bool = False
    scripts: str | None = None  # why the tooling's own tests run
    doc: bool = False
    fuzz: bool = False
    deny: bool = False
    code: bool = False  # CI's `code` filter matches: CI builds, tests and denies this diff
    crates: list[str] = field(default_factory=list)  # whose tests run whole
    readers: list[gate_readers.Reader] = field(default_factory=list)  # whose `module` tests run
    why: dict[str, str] = field(default_factory=dict)  # a reader's file → the changed path it is there for
    smoke: str | None = None  # why the smoke set runs
    modules: dict[str, list[str]] = field(default_factory=dict)  # crate → what the readers run, folders folded
    games: set[str] = field(default_factory=set)  # the play tests asked for (`gate_content.asked`)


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


def makefile_text_change(paths: list[str], against: str | None = None) -> bool:
    """Whether this branch's `Makefile` change is text only, against the merge base with
    `origin/main` (what `fuzz_gate.changed_paths` diffs against), or commit `against`. False when it is not
    changed, or either version cannot be read."""
    if "Makefile" not in paths:
        return False
    find = ["rev-parse", "--verify", f"{against}^{{commit}}"] if against else ["merge-base", "origin/main", "HEAD"]
    base = subprocess.run(["git", *find], cwd=ROOT, capture_output=True, text=True)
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
         sources: dict[str, str] | None = None, shaders: dict[str, str] | None = None, root: Path = ROOT,
         content: dict[str, str] | None = None, printed_only: bool = False,
         manifests: dict[str, set[str]] | None = None, same_code: set[str] | None = None,
         types: dict[str, set[str]] | None = None, moved: set[str] | None = None) -> Plan:
    """Which gates `paths` can break. Needs no git or cargo; `sources`, `shaders` and
    `content` (path → text) are read from the checkout at `root` when not given, and only if the plan needs them.

    `makefile_text`: the `Makefile`'s change moves text only (`makefile_text_only`). Then it
    plans nothing of its own but `scripts`, whose gate mirror reads the `Makefile`:
    no recipe or variable is changed for any other gate to read.

    `printed_only`: nextest's config moves only what it prints (`gate_config.printed_only`).
    `manifests`: the changed manifests that can be narrowed, and the crates each runs
    (`gate_manifest.changes`). `same_code`: the changed scripts of the plan's own whose code
    is what it was (`gate_code.changes`). `types`: the types whose declaration each changed source
    changes (`gate_lua.changes`). `moved`: those whose serde defaults moved (`gate_scripts.changes`)."""
    out = Plan(scripts=gate_scripts.why(paths, gate_scripts.load(root), moved))
    read_md = code_read_markdown(ci_yml)
    crates: set[str] = set()
    found: dict[gate_readers.Reader, None] = {}
    loaded: list[gate_names.Names] = []

    def names() -> gate_names.Names:
        if not loaded:
            loaded.append(gate_names.of(members, gate_readers.load(root, members) if sources is None else sources))
        return loaded[0]

    def take(path: str, picked: gate_modules.Picked) -> None:
        crates.update([picked.whole] if picked.whole else [])
        out.smoke = out.smoke or picked.smoke
        add(path, picked.readers)

    def add(path: str, readers: list[gate_readers.Reader]) -> None:
        out.games |= {gate_content.asked(path, readers)} - {None}
        for r in readers:
            found[r] = None
            out.why.setdefault(r.file, path)

    def let_through(why: str) -> None:
        out.let_through = f"{out.let_through}; {why}" if out.let_through else why

    def cannot(path: str, why: str) -> Plan:
        return Plan(fallback=f"the plan cannot place {path}: {why}")

    for path in sorted(paths):
        if path == "Makefile" and makefile_text or matches(path, UNREAD_FIXTURES):
            continue
        if path == gate_config.NEXTEST and printed_only:
            let_through(gate_config.LET_THROUGH)
            continue
        if manifests is not None and path in manifests:
            ran = manifests[path]
            crates.update(ran)
            out.clippy |= bool(ran)
            out.doc |= bool(ran)
            let_through(f"{path} runs every test of {', '.join(sorted(ran))}" if ran
                        else f"{path} adds no test: only comments or layout changed")
            continue
        if same_code and path in same_code:
            let_through(f"{path} adds no test: only comments, docstrings or layout changed")
            continue
        why = next((why for glob, why in FALLBACK if matches(path, glob)), None)
        crate = crate_of(path, members)
        rust = path.endswith(".rs")
        if path == "build.rs" or (path.endswith("/build.rs") and path.rsplit("/", 1)[0] in members):
            why = "a build script"
        if why is not None:
            return cannot(path, why)
        glob = next((g for g in read_md if matches(path, g)), None)
        if path.endswith(".md") and glob is None:
            continue
        out.clippy |= rust and crate is not None
        out.doc |= rust and crate is not None
        if rust:
            add(path, gate_readers.guarding(path, names().sources))
        if types and path in types:
            through = gate_lua.tests(path, types[path], names())
            if through is None:
                return cannot(path, "a shared test helper reaches it through Lua")
            add(path, through)
        if path.startswith(gate_content.GENERATOR):
            add(path, gate_content.every_game())
        if glob is not None:
            these = gate_readers.readers(path, glob, members, names().sources)
            helper = next((r.file for r in these if r.helper), None)
            if helper or not these:
                return cannot(path, f"{helper}, a shared test helper, reads it" if helper
                              else "code reads it and no reader is found")
            read(path, these, names(), take, add)
        elif path.startswith(gate_shaders.SHADERS) and path.endswith(".wgsl"):
            texts = gate_shaders.load(root) if shaders is None else shaders
            picked = gate_shaders.select(path, names(), texts)
            if picked is None:
                return cannot(path, "a shared test helper reads it")
            take(path, picked)
        elif path.startswith(gate_content.CONTENT):
            files = gate_content.load(root) if content is None else content
            these = gate_content.content(path, members, names(), files)
            if these is None:
                return cannot(path, "a shared test helper reads it")
            out.games |= {r.module for r in these if r.file == gate_content.PLAY_FILE}
            out.smoke = out.smoke or (None if these else f"{path}: nothing names it")
            read(path, these, names(), take, add)
            add(path, gate_content.hashed(names()))
        elif path.startswith(gate_content.GAMES) and (these := gate_content.games(path, members, names().sources)):
            read(path, these, names(), take, add)
        elif path.startswith("tests/"):
            take(path, gate_content.suite(path, members, names()))
        elif crate is not None and rust:
            take(path, gate_modules.select(path, names()))
        elif crate is not None:  # beside the sources: what names it by its file's name
            these = gate_readers.readers(path, path, members, names().sources)
            if not these or any(r.helper for r in these):
                crates.add(crate)
            read(path, these, names(), take, add)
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
    out.crates = sorted(crates)
    out.readers = [r for r in found if r.crate not in crates]
    if out.smoke:
        out.readers += [r for r in gate_modules.smoke(names()) if r not in out.readers and r.crate not in crates]
    out.modules = {c: gate_modules.folded(c, {r.module for r in out.readers if r.crate == c}, names())
                   for c in sorted({r.crate for r in out.readers})}
    return out


def read(path: str, readers: list[gate_readers.Reader], names: gate_names.Names, take, add) -> None:
    """The readers of a changed file that is no source: a test by its module, the code that
    reads it as a change to that code."""
    for r in readers:
        if r.module is None and not r.helper:
            take(path, gate_modules.select(r.file, names))
        elif r.module is not None:
            add(path, [r])


def metadata(root: Path = ROOT) -> list[dict] | str:
    """The workspace's packages, from `cargo metadata`; or why it failed."""
    run = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"],
                         cwd=root, capture_output=True, text=True)
    if run.returncode != 0:
        last = (run.stderr.strip().splitlines() or ["no output"])[-1]
        return f"cargo metadata failed: {last}"
    return json.loads(run.stdout)["packages"]


def members_of(packages: list[dict], root: Path = ROOT) -> dict[str, str]:
    """Member directory → name."""
    members = {}
    for pkg in packages:
        directory = Path(pkg["manifest_path"]).parent.relative_to(root).as_posix()
        members["" if directory == "." else directory] = pkg["name"]
    return members


def of(paths: list[str], packages: list[dict], makefile_text: bool = False, root: Path = ROOT,
       printed_only: bool = False, against: str | None = None) -> Plan:
    """The plan of `paths` over the checkout at `root`, whose workspace holds `packages`; the
    old side of a manifest or a plan script is read at `against` (none: the merge base with
    `origin/main`)."""
    members = members_of(packages, root)
    out = plan(paths, members, (root / CI).read_text(), makefile_text, root=root,
               printed_only=printed_only, manifests=gate_manifest.changes(paths, members, against, root),
               same_code=gate_code.changes(paths, against, root),
               types=gate_lua.changes(paths, against, root), moved=gate_scripts.changes(paths, against, root))
    unread = gate_lua.unread(paths, against, root)
    if unread:
        out.let_through = f"{out.let_through}; {unread}" if out.let_through else unread
    return out


def here() -> Plan:
    """This checkout's plan, as a coder asks it."""
    packages = metadata()
    if isinstance(packages, str):
        return Plan(fallback=packages)
    paths = fuzz_gate.changed_paths()
    if paths is None:
        return Plan(fallback="git cannot say what the branch changes (no origin/main?)")
    return of(paths, packages, makefile_text_change(paths), printed_only=gate_config.printed_change(paths))
