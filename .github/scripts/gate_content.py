#!/usr/bin/env python3
"""What a changed test game or integration test runs, for the gate plan (`gate_plan.py`).

Each changes something few tests can see, so placing them is what keeps a branch's gates
from being every gate there is. Like `gate_readers.py`, whose `Reader`s this returns, the
tests are **found, not listed**:

- **A test game** (`games/<name>/`, `games`) runs its own play test and the tests that
  generate it; `games/shared/`, and the generator (`GENERATOR`), every game's. The code that plays them
  plays one, `RUNNER_GAME`. **No other change plays any** (`unplayed`): a game is a signal its coder picks (`docs/testing.md`,
  *Test games*), and the full run of `main` (`make full-run`) plays them all. A test generates a game when its file starts
  the `game` binary, or calls `games_dir`, and names the game.
- **A content file of the engine** (`CONTENT`, `content`) runs what reads it (#3289: a
  recipe once ran every gate, an hour of a review round): the sources whose string literals
  name the file, a folder over it, or its own name beside a mention of its folder; a test
  game whose scripts name the file; the tests that reach it through the code that holds it
  (`gate_held.py`: an embedded script is run by what seeds it); and the same for whatever names it in turn (a recipe
  that instances a part, a script that `require`s another). `HASHED` runs beside them.
- **A test of the root package** (`tests/**`, `suite`) runs its own module and those of the
  files that use it (`gate_suite.py`); a file beside the tests, the ones that name it.

`None` from any of them: it cannot be placed, and the caller falls back. Pure over the
sources it is given.
"""

from __future__ import annotations

import re
from pathlib import Path

import gate_held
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
#: The engine's content: no file of it can break a build. `engine/shaders/` has its own rule.
CONTENT = tuple(f"engine/{folder}/" for folder in ("fonts", "icon", "materials", "models", "scripts", "textures"))
#: What hashes all of `engine/` (the stamp a build is held to), so runs for any content file.
HASHED = "crates/core/src/project/engine/content_tests.rs"
#: Folders whose files are also seeded into a project's `assets/`, where their names are theirs.
SEEDED = ("materials", "scripts")
#: What makes a lone folder name (`"textures"`, which every project has) the engine's.
OF_THE_ENGINE = re.compile(r"\bengine_(?:dir|path)\b|\.engine\b")
LUA_COMMENT = re.compile(r"--\[\[.*?\]\]|--[^\n]*", re.S)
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
    runs = path.startswith("tests/") and any(r.file == PLAY_FILE for r in readers)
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


def load(root: Path) -> dict[str, str]:
    """The engine's content files and the test games' scripts, path → text."""
    files = [f for folder in CONTENT for f in (root / folder).rglob("*")]
    files += (root / GAMES).rglob("*.lua")
    return {f.relative_to(root).as_posix(): f.read_text(errors="replace") for f in sorted(files) if f.is_file()}


def users(path: str, files: dict[str, str]) -> list[str]:
    """`path` and every content file that names it, however far."""
    out = [path]
    for at in out:
        name = at.removeprefix("engine/")
        said = rf"(?<![\w-]){re.escape(name)}(?![\w.-])"
        if name.startswith("scripts/") and name.endswith(".lua"):  # `require("ui.range_axis")`
            module = name.removeprefix("scripts/").removesuffix(".lua").replace("/", ".")
            said += rf"""|require\s*\(?\s*["']{re.escape(module)}["']"""
        found = re.compile(said)
        out += [f for f, text in files.items() if f.startswith(CONTENT) and f not in out and found.search(text)]
    return out


def naming(path: str, files: dict[str, str]):
    """A source (as `gate_readers.code` gives it) → where its literals name the content file."""
    parts = path.removeprefix("engine/").removesuffix(".meta").split("/")
    name = re.escape(parts[-1])
    exists = {f.removeprefix("engine/") for f in files if f.startswith(CONTENT)}
    exists |= {f[:at] for f in exists for at in range(len(f)) if f[at] == "/"}
    # A path of two parts or more that ends the file's own: `parts/joints.graph.json`.
    tail = re.compile("|".join(rf"(?<![\w-]){re.escape('/'.join(parts[at:]))}(?![\w.-])"
                               for at in range(len(parts) - 1)))
    folders = ["/".join(parts[:end]) for end in range(len(parts) - 1, 0, -1)]
    # A script's live instance is asked for by its stem: `Scene.GetScript(id, 'slider')`.
    by_stem = re.compile(rf"""GetScript\s*\(.{{0,80}}?,\s*\\?["']{re.escape(parts[-1][:-4])}\\?["']""") \
        if parts[0] == "scripts" and parts[-1].endswith(".lua") else None

    def over(body: str, of_engine: bool) -> bool:
        """Whether a literal names a folder over the file, and no other file or folder in it."""
        for folder in folders:
            start = rf"(?:^|(?<![\w-])engine/){re.escape(folder)}" if "/" in folder or of_engine \
                else rf"(?<![\w-])engine/{re.escape(folder)}"
            for m in re.finditer(rf"{start}(?![\w-])((?:/[\w.-]+)*)", body):
                if not m[1] or (folder + m[1]).rstrip(".") not in exists:
                    return True
        return False

    def reads(source: str) -> list[int]:
        literals = [(at, re.sub(r"""^b?r?#*["']|["']#*$""", "", text)) for at, text in gate_readers.literals(source)]
        of_engine = OF_THE_ENGINE.search(source) is not None
        out = [at for at, body in literals if over(body, of_engine) or tail.search(body)
               or by_stem and by_stem.search(body)]
        if of_engine or parts[0] in SEEDED:  # a source that joins the name onto the engine's folder
            out += [at for at, body in literals if re.search(rf"(?<![\w.-]){name}(?![\w.-])", body)]
        return out

    return reads


def wears(path: str, script: str, files: dict[str, str]) -> bool:
    """Whether a game's script names the file: in full, or a folder over it and its name."""
    name = path.removeprefix("engine/").removesuffix(".meta")
    source = gate_readers.code(LUA_COMMENT.sub(" ", script))
    bodies = [text[1:-1] for _, text in gate_readers.literals(source)]
    if any(re.search(rf"(?<![\w-]){re.escape(name)}(?![\w.-])", body) for body in bodies):
        return True
    own = name.rsplit("/", 1)[-1]
    folders = [name[:at] for at in range(len(name)) if name[at] == "/"]
    named = any(re.search(rf"engine/{re.escape(f)}/?$", body) for f in folders for body in bodies)
    return named and any(body in (own, own.removesuffix(".graph.json")) for body in bodies)


def content(path: str, members: dict[str, str], names: gate_names.Names, files: dict[str, str]) -> list[Reader] | None:
    """What reads the content file at `path`; empty, nothing names it; `None`, a test helper
    too widely used to follow does."""
    out: list[Reader] = []
    for at in users(path, files):
        parts = at.removeprefix("engine/").removesuffix(".meta").split("/")
        said = {parts[-1], parts[-1].removesuffix(".graph.json").removesuffix(".lua"), *parts[:-1]}
        reads = naming(at, files)
        for reader in gate_readers.found(reads, members, names.sources,
                                         lambda file: any(word in names.sources[file] for word in said)):
            # A production reader's `importers` only say its module's name (`files::`), which
            # too many do: who really names it is found when it runs as a change to it.
            if not (where := reads(gate_readers.code(names.sources[reader.file]))):
                continue
            tests = gate_modules.of_namer(reader.file, names) if reader.helper else [reader]
            production = reader.module is None and not gate_readers.is_test_file(reader.file)
            through = gate_held.tests(reader.file, where, names) if production else []
            if tests is None or through is None:
                return None
            tests = tests + through
            # A game is played only for a file its scripts name, not for who else does.
            out += [r for r in tests if r.file != PLAY_FILE]
        games = {f.split("/")[1] for f, text in files.items() if f.startswith(GAMES) and wears(at, text, files)}
        out += every_game() if SHARED in games else [
            Reader(PLAY_FILE, ROOT_PACKAGE, f"{PLAY_TESTS}::{game}") for game in sorted(games)]
    return list(dict.fromkeys(out))


def hashed(names: gate_names.Names) -> list[Reader]:
    crate = names.members[gate_readers.member_of(HASHED, names.members)]
    return [Reader(HASHED, crate, module) for module in gate_modules.tests_of(HASHED, names)]
