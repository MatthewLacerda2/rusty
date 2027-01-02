#!/usr/bin/env python3
"""Which tests a changed `.rs` of a crate runs, for the gate plan (`gate_plan.py`, #3266).

A crate is no unit: `rusty-render` alone holds some two thousand tests, and a change to one
of its folders used to run them all. The unit is the **module folder**:

- **its own tests** (`unit`): those of the files that sit in the changed file's folder, and of
  the changed file's own submodules. The folder's other subfolders are units of their own.
  Directly under `src/`, where a folder is the crate, the file's own module. A folder
  with no test runs those of the nearest one over it that has some (`above`), and what it
  lacks is still said to the smoke set.
- **the tests of the files that name it** (`gate_names.py`), one step out, in any crate: a
  dependent runs because it names what changed, not because it depends on it. A test helper
  that names it holds no test, so the tests that use the helper run (`of_namer`).

- **the tests a module left behind** (`tied`): when another crate names it again as its own
  (`pub use rusty_gpu::textures::*` in `rusty-render`'s `gpu/textures/`), those of that folder,
  as if the file still sat there. The files of its own crate that name it bring theirs.

**A small crate runs whole** (all but `NARROWED`): its tests take seconds, and it is flat enough
that its files lean on each other. What names the change in other crates still runs by name.

A changed test file runs itself and the files that use it; one that is gone, its folder. A file everything goes through (a
crate root, a name too widely said) runs its own and the **smoke set** (`SMOKE`), and so does
a change no test is found for: a plan of no test would say nothing was asked.
A source that defines how something is stored (`STORES`) runs the test that loads the scenes on
disk: it reads the format through serde and names no type (#3259's red).
Pure over the sources it is given.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from functools import lru_cache

import gate_names
import gate_readers
import gate_suite
from gate_readers import Reader

#: Whole frames and whole ticks, for a change no single module's tests stand for: (file, module,
#: what it is the look at). Few and quick: the full run of `main` is the full look.
SMOKE = [
    ("tests/gpu/stills/scene.rs", "gpu::stills::scene", "whole frames of four games' scenes, their work counted"),
    ("tests/gpu/stills/tick.rs", "gpu::stills::tick", "a still tick's poses, palettes and layouts, counted"),
    ("tests/gpu/stills/rays.rs", "gpu::stills::rays", "a still scene with the surface cache on, its rays counted"),
    ("tests/gpu/cascaded_shadows_screenshot.rs", "gpu::cascaded_shadows_screenshot", "a lit frame's sun shadows"),
    ("tests/gpu/play_restore.rs", "gpu::play_restore", "Play and Stop leave the frame a new renderer draws"),
    ("crates/render/src/gpu/pipelines/tests/lazy_tests.rs", "gpu::pipelines::lazy_tests", "every pipeline builds"),
    ("tests/demo_replay/mod.rs", "demo_replay::a_recorded_run_replays_bit_for_bit", "the sim is deterministic"),
    ("tests/bot_player_session.rs", "bot_player_session", "a scripted game plays to its end"),
    ("tests/scene_roundtrip.rs", "scene_roundtrip", "a scene saves and loads as it was"),
]
#: The crates whose tests are told apart. Every other's ran whole in under a minute: 34 s for
#: `rusty-lighting`, 16 s for `rusty-navigation`, 8 s and less for the rest (4 cores, the `dev`
#: suite, 2026-12-29), against minutes for these. One that grows past a minute joins them.
NARROWED = ("rusty", "rusty-dev", "rusty-render")
#: What says a file builds a pipeline, and the test that counts them all: a pass added to one
#: folder turned it red twice (#1847, #2228), and it names no pass.
BUILDS = re.compile(r"\bcreate_\w*pipeline\w*\b|\bLazyPipeline\b")
BUILDERS = ("rusty-gpu", "rusty-ibl", "rusty-postfx", "rusty-rays", "rusty-render", "rusty-uidraw")
COUNTED = next(row for row in SMOKE if row[1].endswith("::lazy_tests"))[:2]
#: What says a file defines a stored shape, and the test that reads every kept scene.
STORES = re.compile(r"\b(?:Des|S)erialize\b")
STORED = next(row for row in SMOKE if row[1] == "scene_roundtrip")[:2]
#: What says a file does work a still scene's budget counts, and the budget that counts it: the
#: first row that fits. Its own folder's tests hold what it draws, never how often (#3370).
BUDGETS = [(re.compile(said), under, next(row for row in SMOKE if row[1] == f"gpu::stills::{scene}")[:2]) for said, under, scene in (
    (r"\bcount_tick_work\b", "crates/", "tick"),
    (r"\bCounted(?:Encoder|Queue)\b", "crates/render/src/postfx/effects/surface_cache/", "rays"),
    (r"\bCounted(?:Encoder|Queue)\b", "crates/gpu/src/", "scene"),
    (r"\bCounted(?:Encoder|Queue)\b", "crates/ibl/src/", "scene"),
    (r"\bCounted(?:Encoder|Queue)\b", "crates/postfx/src/", "scene"),
    (r"\bCounted(?:Encoder|Queue)\b", "crates/rays/src/", "scene"),
    (r"\bCounted(?:Encoder|Queue)\b", "crates/uidraw/src/", "scene"),
    (r"\bCounted(?:Encoder|Queue)\b", "crates/render/src/", "scene"))]
# The test modules a file declares, inline or in a file of their own.
TEST_MODULES = re.compile(r"#\[cfg\((?:all\(\s*)?test\b[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*([{;])")
ROOTS = ("lib.rs", "main.rs")


@dataclass(frozen=True)
class Picked:
    """The tests one changed file runs; `whole`, a crate whose tests cannot be told apart."""

    readers: list[Reader]
    whole: str | None = None
    smoke: str | None = None  # why the smoke set runs


def tests_of(path: str, names: gate_names.Names) -> list[str]:
    """The modules that hold `path`'s own tests."""
    text = names.sources.get(path, "")
    module = names.module(path)
    source = gate_readers.bare(text)
    declared = [name for name, _ in TEST_MODULES.findall(source)]
    if path.endswith(ROOTS) and module is None:
        return declared
    if module is None:
        return []
    first = TEST_MODULES.search(source)
    if gate_readers.HAS_TEST.search(source[:first.start()] if first else source):
        return [module]
    return [f"{module}::{name}" for name in declared]


@lru_cache(maxsize=None)
def every(crate: str, names: gate_names.Names) -> frozenset[str]:
    """The modules that hold each of `crate`'s tests."""
    return frozenset(m for f in names.sources if names.members[gate_readers.member_of(f, names.members)] == crate
                     for m in tests_of(f, names))


def folded(crate: str, modules: set[str], names: gate_names.Names) -> list[str]:
    """`modules` of `crate`, a folder whose every test module is among them said by its own name."""
    held = every(crate, names)
    out: set[str] = set()
    for module in modules:
        parts = module.split("::")
        above = ("::".join(parts[:n]) for n in range(1, len(parts)))
        out.add(next((a for a in above if a not in held
                      and {m for m in held if m.startswith(a + "::")} <= modules), module))
    return sorted(m for m in out if not any(m.startswith(o + "::") for o in out))


def unit(path: str, names: gate_names.Names) -> list[Reader]:
    """The tests of the folder `path` sits in, and of its own submodules."""
    directory = gate_readers.member_of(path, names.members)
    crate, top = names.members[directory], f"{directory}/src" if directory else "src"
    folder = path.rsplit("/", 1)[0]
    own = path.removesuffix(".rs") + "/"
    beside = [path] if folder == top else sorted(
        f for f in names.sources if f.rsplit("/", 1)[0] == folder or f.startswith(own))
    if folder == top:
        beside += sorted(f for f in names.sources if f.startswith(own))
    return [Reader(f, crate, module) for f in beside for module in tests_of(f, names)]


def above(path: str, names: gate_names.Names) -> list[Reader]:
    """For a file with no test in its folder: those of the nearest folder over it that has some."""
    top = f"{gate_readers.member_of(path, names.members)}/src".lstrip("/")
    folder = path.rsplit("/", 1)[0].rpartition("/")[0]
    while folder.startswith(top + "/"):
        if found := unit(f"{folder}/mod.rs", names):
            return found
        folder = folder.rpartition("/")[0]
    return []


def tied(path: str, names: gate_names.Names) -> list[Reader]:
    """The tests `path`'s module left in a crate above its own: they draw through that crate,
    and name nothing of the file."""
    return [r for folder in names.folders(path) for r in unit(f"{folder}mod.rs", names)]


def of_namer(file: str, names: gate_names.Names) -> list[Reader] | None:
    """The tests a file that names the change stands for: its own, or a test helper's users';
    `None`, a helper too widely used to follow."""
    crate = names.members[gate_readers.member_of(file, names.members)]
    if own := [Reader(file, crate, module) for module in tests_of(file, names)]:
        return own
    if not gate_readers.is_test_file(file):
        return []
    if not file.startswith("tests/"):
        return unit(file, names)
    users = gate_suite.readers(file, names.sources)
    # A folder's `mod.rs` holds no test of its own, and its module runs its files'.
    return None if users is None else [
        r for r in users if r != gate_suite.LAYOUT and gate_readers.holds_tests(r.file, names.sources)]


def smoke(names: gate_names.Names) -> list[Reader]:
    return [Reader(file, names.members[gate_readers.member_of(file, names.members)], module)
            for file, module, _ in SMOKE if file in names.sources]


def select(path: str, names: gate_names.Names) -> Picked:
    """What a change to the `.rs` at `path` runs."""
    directory = gate_readers.member_of(path, names.members)
    crate = names.members[directory]
    small = crate not in NARROWED
    root, binary = path.rsplit("/", 1)[-1] in ROOTS, gate_names.binary(path)
    tested = binary and gate_readers.HAS_TEST.search(names.sources.get(path, ""))  # no module names them
    if tested or names.module(path) is None and not root and not binary and not small:
        return Picked([], whole=crate)
    users, wide = names.namers(path) if binary or not root else (set(), [])
    wide += ["the crate's root"] if root else []
    out, folder = [], path.rsplit("/", 1)[0]
    silent: list[str] = []  # the namers outside the folder that no test stands for
    heard = False  # whether a test stands for any namer
    if not small and not binary:
        out = unit(path, names) if not gate_readers.is_test_file(path) else [
            Reader(path, crate, module) for module in tests_of(path, names)]
        out = out or unit(path, names)  # a helper of the folder's tests, or a test file that is gone
    for file in sorted(users):
        at = names.members[gate_readers.member_of(file, names.members)]
        if not small or at != crate:
            tests = of_namer(file, names)
            heard = heard or bool(tests)
            silent += [file] if not tests and file.rsplit("/", 1)[0] != folder else []
            out += tests or []
            wide += [file] if tests is None else []
        else:
            out += tied(file, names)
    out += tied(path, names)
    why = f"{path}: everything goes through {', '.join(wide[:3])}" if wide else None
    if not (out or small or wide):
        why = f"{path}: no test names it"
    if silent and not heard and not why:
        why = f"{path}: {silent[0]} names it, and no test names that"
    # Beside the smoke set, never in its place: neither test looks at what the change does.
    if not gate_readers.is_test_file(path) and STORES.search(gate_readers.bare(names.sources.get(path, ""))):
        out.append(Reader(STORED[0], gate_suite.ROOT_PACKAGE, STORED[1]))
    if crate in BUILDERS and BUILDS.search(gate_readers.bare(names.sources.get(path, ""))):
        out.append(Reader(COUNTED[0], "rusty-render", COUNTED[1]))
    if not gate_readers.is_test_file(path):
        source = gate_readers.bare(names.sources.get(path, ""))
        budget = next((test for said, under, test in BUDGETS if path.startswith(under) and said.search(source)), None)
        out += [Reader(budget[0], gate_suite.ROOT_PACKAGE, budget[1])] if budget else []
    if not (small or binary or unit(path, names)):
        out += above(path, names)
    return Picked(list(dict.fromkeys(out)), whole=crate if small else None, smoke=why)
