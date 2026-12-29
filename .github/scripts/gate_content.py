#!/usr/bin/env python3
"""What a changed test game or integration test runs, for the gate plan (`gate_plan.py`).

Each changes something few tests can see, so placing them is what keeps a branch's gates
from being every gate there is. Like `gate_readers.py`, whose `Reader`s this returns, the
tests are **found, not listed**:

- **A test game** (`games/<name>/`, `games`) runs its own play test and the tests that
  generate it; `games/shared/`, and the generator (`GENERATOR`), every game's. The code that plays them
  plays one, `RUNNER_GAME`. **No other change plays any** (`unplayed`): a game is a signal its coder picks (`docs/testing.md`,
  *Test games*), and the nightly run of `main` plays them all. A test generates a game when its file starts
  the `game` binary, or calls `games_dir`, and names the game.
- **A test of the root package** (`tests/**`, `suite`) runs its own module and those of the
  files that use it (`gate_suite.py`); a file beside the tests, the ones that name it.

`None` from any of them: it cannot be placed, and the caller falls back. Pure over the
sources it is given.
"""

from __future__ import annotations

import re

import gate_modules
import gate_names
import gate_readers
import gate_suite
from gate_modules import Picked
from gate_readers import Reader
from gate_suite import ROOT_PACKAGE

GAMES = "games/"
SHARED = "shared"
PLAY_TESTS = "gpu::test_games"  # a test a game, `tests/gpu/test_games/mod.rs`
PLAY_FILE = "tests/gpu/test_games/mod.rs"
#: What builds and plays every game: the code of the `game` binary.
GENERATOR = ("crates/dev/src/game/", "src/bin/game.rs")
EVERY_GAME = f"{PLAY_TESTS}::every_folder_under_games_has_a_test"  # plays none
#: What plays when the code that plays a game changes (its command, its budget): one shows
#: whether it works, and the heaviest is the one a budget cut too far fails first.
RUNNER_GAME = f"{PLAY_TESTS}::grove"
GENERATES = re.compile(r'\bgames_dir\b|"game"|"CARGO_BIN_EXE_game"')


def named_in(source: str, pattern: str) -> list[int]:
    """Where a string literal of `source` (as `gate_readers.code` gives it) matches."""
    found = re.compile(pattern)
    return [at for at, text in gate_readers.literals(source) if found.search(text)]


def games(path: str, members: dict[str, str], sources: dict[str, str]) -> list[Reader] | None:
    """The tests that play or generate the game holding `path`."""
    name, slash, _ = path.removeprefix(GAMES).partition("/")
    if not slash:
        return None
    out = every_game() if name == SHARED else [
        Reader(PLAY_FILE, ROOT_PACKAGE, module) for module in (f"{PLAY_TESTS}::{name}", EVERY_GAME)]
    folder = rf"(?<![\w/-])games/{re.escape(name)}(?![\w-])"
    whole = rf'^"{re.escape(name)}(?:/[^"]*)?"$'

    def reads(source: str) -> list[int]:
        return named_in(source, folder) + (named_in(source, whole) if GENERATES.search(source) else [])

    # `mod.rs` is out: its `games!` list is the `PLAY_TESTS` above, placed already. Its sibling
    # files are read like any other test, so one that checks a single game (`station_x.rs`) runs.
    found = gate_readers.found(reads, members, sources, lambda file: file != PLAY_FILE)
    return None if any(r.helper for r in found) else out + found


def asked(path: str, readers: list[Reader]) -> str | None:
    """The play tests a change to `path` asks for: `PLAY_TESTS` for every game's, or one."""
    if path.startswith(GENERATOR) or path.startswith(f"{GAMES}{SHARED}/"):
        return PLAY_TESTS
    if path.startswith(GAMES):
        return f"{PLAY_TESTS}::{path.split('/')[1]}"
    runs = path.startswith("tests/") and any(r.file == PLAY_FILE and r.module == PLAY_TESTS for r in readers)
    return RUNNER_GAME if runs else None


def unplayed(games: set[str]) -> str | None:
    """The filterset of the play tests a plan asking for `games` leaves out; `None`: it plays all."""
    if PLAY_TESTS in games:
        return None
    kept = "".join(f" - test(={test})" for test in sorted({EVERY_GAME, *games}))
    return f"(package(={ROOT_PACKAGE}) & test(/^{PLAY_TESTS}::[^:]+$/){kept})"


def every_game() -> list[Reader]:
    return [Reader(PLAY_FILE, ROOT_PACKAGE, PLAY_TESTS)]


def suite(path: str, members: dict[str, str], names: gate_names.Names) -> Picked:
    """The tests a change to `path`, under `tests/`, can break; a file beside the tests is
    known by its name alone."""
    if path.endswith(".rs"):
        found = gate_suite.readers(path, names.sources)
        if found is not None:
            return Picked(found)
        # Used by most of the suite, or placed where its module cannot be read.
        own = [Reader(path, ROOT_PACKAGE, m) for m in gate_modules.tests_of(path, names)]
        return Picked(own + [gate_suite.LAYOUT], smoke=f"{path}: most of the suite uses it")
    name = rf"(?<![\w.-]){re.escape(path.rsplit('/', 1)[-1])}"
    out = gate_readers.found(lambda source: named_in(source, name), members, names.sources)
    return Picked(out) if out and all(r.module and not r.helper for r in out) else Picked([], whole=ROOT_PACKAGE)
