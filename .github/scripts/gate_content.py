#!/usr/bin/env python3
"""What a changed shader, test game or integration test runs, for the gate plan (`gate_plan.py`).

Each of these changes something few tests can see, and a renderer branch changes all three,
so placing them is what keeps its gates from being every gate there is. Like
`gate_readers.py`, whose `Reader`s this returns, the tests are **found, not listed**:

- **A shader** (`engine/shaders/**.wgsl`, `shaders`) is the source of two crates as their
  own `.rs` is: `rusty-render` draws with it and `rusty-shadergen` composes it, so both run
  whole, and what depends on them is CI's, as for any crate. Any other test that names the
  file, or the shader folder, runs by its module (a Rust mirror of a constant).
- **A test game** (`games/<name>/`, `games`) runs its own play test and the tests that
  generate it; `games/shared/` runs every game's. A test generates a game when its file starts
  the `game` binary, or calls `games_dir`, and names the game.
- **A test of the root package** (`tests/**`, `suite`) runs its own module and those of the
  files that use it (`gate_suite.py`); a file beside the tests, the ones that name it.

`None` from any of them: it cannot be placed, and the caller falls back. Pure over the
sources it is given.
"""

from __future__ import annotations

import re

import gate_readers
import gate_suite
from gate_readers import Reader
from gate_suite import ROOT_PACKAGE

SHADERS = "engine/shaders/"
SHADER_CRATES = ("rusty-render", "rusty-shadergen")
GAMES = "games/"
SHARED = "shared"
PLAY_TESTS = "gpu::test_games"  # a test a game, `tests/gpu/test_games/mod.rs`
PLAY_FILE = "tests/gpu/test_games/mod.rs"
EVERY_GAME = f"{PLAY_TESTS}::every_folder_under_games_has_a_test"
GENERATES = re.compile(r'\bgames_dir\b|"game"|"CARGO_BIN_EXE_game"')


def named_in(source: str, pattern: str) -> list[int]:
    """Where a string literal of `source` (as `gate_readers.code` gives it) matches."""
    found = re.compile(pattern)
    return [at for at, text in gate_readers.literals(source) if found.search(text)]


def shaders(path: str, members: dict[str, str], sources: dict[str, str]) -> list[Reader] | None:
    """The tests outside `SHADER_CRATES` that read the shader `path`: a literal naming the
    file from the shader folder down, or that folder and no file of it."""
    inside = path.removeprefix(SHADERS)
    pattern = rf"(?<![\w.-]){re.escape(inside)}|(?<![\w-])engine/shaders/?(?![\w/-])"
    out = gate_readers.found(lambda source: named_in(source, pattern), members, sources,
                             lambda file: members[gate_readers.member_of(file, members)] not in SHADER_CRATES)
    return None if any(r.helper for r in out) else out


def games(path: str, members: dict[str, str], sources: dict[str, str]) -> list[Reader] | None:
    """The tests that play or generate the game holding `path`."""
    name, slash, _ = path.removeprefix(GAMES).partition("/")
    if not slash:
        return None
    play = [PLAY_TESTS] if name == SHARED else [f"{PLAY_TESTS}::{name}", EVERY_GAME]
    out = [Reader(PLAY_FILE, ROOT_PACKAGE, module) for module in play]
    folder = rf"(?<![\w/-])games/{re.escape(name)}(?![\w-])"
    whole = rf'^"{re.escape(name)}(?:/[^"]*)?"$'

    def reads(source: str) -> list[int]:
        return named_in(source, folder) + (named_in(source, whole) if GENERATES.search(source) else [])

    # `mod.rs` is out: its `games!` list is the `PLAY_TESTS` above, placed already. Its sibling
    # files are read like any other test, so one that checks a single game (`station_x.rs`) runs.
    found = gate_readers.found(reads, members, sources, lambda file: file != PLAY_FILE)
    return None if any(r.helper for r in found) else out + found


def suite(path: str, members: dict[str, str], sources: dict[str, str]) -> list[Reader] | None:
    """The tests a change to `path`, under `tests/`, can break; a file beside the tests is
    known by its name alone."""
    if path.endswith(".rs"):
        return gate_suite.readers(path, sources)
    name = rf"(?<![\w.-]){re.escape(path.rsplit('/', 1)[-1])}"
    out = gate_readers.found(lambda source: named_in(source, name), members, sources)
    return out if out and all(r.module and not r.helper for r in out) else None
