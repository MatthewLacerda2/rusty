#!/usr/bin/env python3
"""Which sources name a changed one, for the gate plan (`gate_modules.py`).

One step out: the files that name something the changed file exports, never the files
that name those (the closure of `Renderer` is the crate). A file is a `namer` when its code

- **says a name only the changed file defines**: a type or a constant anywhere, a function
  where it is called or imported (a local of the same name is no use of it);
- **goes through the changed module by path**, for a name several files define: inside the
  crate (`super::refresh`, `crate::ibl::realtime`) or from another (`across`:
  `rusty_render::ibl::live`, `rusty::render::ibl::live`, or the name itself where a module
  above re-exports it, `rusty_render::wake`; inside a crate that names the module again as its
  own, `aliased`: `pub use rusty_gpu::ops` makes `crate::gpu::ops` one);
- **calls a Lua function it registers** (`"SetShadowDistance"` in a file of the API's), from
  a script held in a string: a test of the API names no Rust item;
- **starts the binary it is** (`engine_bin!("play")`; `src/main.rs` is `rusty`).

A name more than `WIDEST` files say is one everything goes through (`Renderer`, `Scene`):
its users are not run, and the answer says so (`wide`), for the plan to run the smoke set.
Names alone, so a word that only looks like one counts too: more runs, never less. What no
name shows (a value read through a trait, a file format) is the full run's (`make full-run`).
Pure over the sources it is given.
"""

from __future__ import annotations

import re
from collections import Counter
from functools import lru_cache

import gate_readers
import gate_suite

#: Files past which a name's users say nothing about the change: the same limit, for the
#: same reason, as a root helper's.
WIDEST = gate_suite.WIDEST
VISIBLE = r"\bpub(?:\([^)]*\))?\s+(?:(?:const|async|unsafe|extern\s*\"\")\s+)*"
ITEM = r"(?:fn|struct|enum|union|trait|type|const|static)\s+(\w+)"
EXPORT = re.compile(VISIBLE + ITEM + r"|macro_rules!\s*(\w+)")
DEFINED = re.compile(r"\b" + ITEM + r"|macro_rules!\s*(\w+)")
LUA_API = "crates/script/src/api/"
LUA_NAME = re.compile(r'^"([A-Z]\w+)"$')
BINARY = re.compile(r'\bengine_bin!\s*\(\s*"([^"]*)"|"CARGO_BIN_EXE_([^"]*)"')
AGAIN = re.compile(r"\bpub(?:\([^)]*\))?\s+use\s+([^;]+);")
FUNCTION = re.compile(r"[a-z_]\w*")


def items(pattern: re.Pattern, text: str) -> set[str]:
    return {name for found in pattern.findall(gate_readers.bare(text)) for name in found if name and name != "_"}


def lua_names(path: str, text: str) -> set[str]:
    """The functions an API file registers, by the literals that name them."""
    if not path.startswith(LUA_API) or gate_readers.is_test_file(path):
        return set()
    found = (LUA_NAME.match(s) for _, s in gate_readers.literals(gate_readers.code(text)))
    return {m[1] for m in found if m}


def says(name: str, text: str) -> bool:
    """Whether the source's code uses `name`, as an item."""
    if name not in text:
        return False
    use = rf"\b{name}\b"
    if FUNCTION.fullmatch(name):  # one plain word is a field's name as often as an import's
        grouped = r"|[{,]\s*" if "_" in name else ""
        use = rf"(?:::{grouped}){name}\b|\b{name}\s*(?:\(|!|::)"
    return re.search(use, gate_readers.bare(text)) is not None


def scripted(name: str, text: str) -> bool:
    """Whether a string of the source holds a script that calls the Lua function `name`."""
    if name not in text:
        return False
    call = re.compile(rf"[.:]{name}\b")
    return any(call.search(s) for _, s in gate_readers.literals(gate_readers.code(text)))


def binary(path: str) -> str | None:
    """The engine binary `path` is a file of (`src/bin/play.rs`, `src/bin/session_mcp/`, `src/main.rs`)."""
    if path == "src/main.rs":
        return gate_suite.ROOT_PACKAGE
    found = re.match(r"src/bin/(\w+)(?:\.rs$|/)", path)
    return found[1] if found else None


@lru_cache(maxsize=None)
def resolved(text: str) -> tuple[tuple[str, ...], ...]:
    """Every path the source names, one that starts at an imported name written out from its `use`."""
    found = gate_suite.paths(text)
    bound = {alias or path[-1]: path for path, alias in found if len(path) > 1}
    return tuple(dict.fromkeys(full for path, _ in found
                               for full in (path, *([bound[path[0]] + path[1:]] if path[0] in bound else []))))


@lru_cache(maxsize=None)
def rooted(text: str) -> dict[str, tuple[tuple[str, ...], ...]]:
    """[`resolved`]'s paths by their first name: a source's hundreds start at a few crates."""
    out: dict[str, list[tuple[str, ...]]] = {}
    for path in resolved(text):
        out.setdefault(path[0], []).append(path)
    return {first: tuple(paths) for first, paths in out.items()}


class Names:
    """The names of one set of sources; what every file defines is counted once."""

    def __init__(self, members: dict[str, str], sources: dict[str, str]):
        self.members, self.sources = members, sources
        self.count = Counter(name for text in sources.values() for name in items(DEFINED, text))
        self.lua = Counter(name for path, text in sources.items() for name in lua_names(path, text))

    @lru_cache(maxsize=None)
    def module(self, path: str) -> str | None:
        return gate_readers.module_of(path, gate_readers.member_of(path, self.members), self.sources)

    def through(self, path: str) -> set[str]:
        """The files of `path`'s crate that go through its module by path."""
        module, directory = self.module(path), gate_readers.member_of(path, self.members)
        if not module or path.endswith("/mod.rs"):  # a folder's own file: every path into the folder does
            return set()
        inside = f"{directory}/src/" if directory else "tests/"
        target, last = tuple(module.split("::")), module.rsplit("::", 1)[-1]
        return {f for f, text in self.sources.items() if f.startswith(inside) and last in text and f != path
                and gate_suite.uses(text, tuple((self.module(f) or "").split("::")), target)}

    @lru_cache(maxsize=None)
    def again(self, library: str) -> tuple[tuple[str, tuple[str, ...], tuple[str, ...]], ...]:
        """Every module of `library` another crate names as its own: the crate's folder, the path
        it gets there, and its path in `library`."""
        out = []
        for file, text in self.sources.items():
            if library not in text or self.members[gate_readers.member_of(file, self.members)].replace("-", "_") == library:
                continue
            at = tuple((self.module(file) or "").split("::")) if self.module(file) else ()
            for tree in AGAIN.findall(gate_readers.bare(text)):
                for full in gate_suite.expand(tree):
                    path, _, alias = full.partition(" as ")
                    names = tuple(n.strip() for n in path.split("::"))
                    if names[0] == library:
                        own = () if names[-1] == "*" else (alias.strip() or names[-1],)
                        out.append((gate_readers.member_of(file, self.members), at + own, names[1:-1] if not own else names[1:]))
        return tuple(out)

    @lru_cache(maxsize=None)
    def spelled(self, path: str) -> frozenset[tuple[str, tuple[str, ...]]]:
        """The names other crates give `path`'s module as their own: the crate's folder, the path there."""
        module, at = self.module(path), gate_readers.member_of(path, self.members)
        if not module:
            return frozenset()
        target = tuple(module.split("::"))
        return frozenset((directory, here + target[len(there):])
                         for directory, here, there in self.again(self.members[at].replace("-", "_"))
                         if directory and target[:len(there)] == there)

    def aliased(self, path: str) -> set[str]:
        """The files that go through `path`'s module by the name another crate gives it."""
        if path.endswith("/mod.rs"):  # as `through`
            return set()
        return {f for directory, name in self.spelled(path) for f, text in self.sources.items()
                if f.startswith(f"{directory}/src/") and name[-1] in text
                and gate_suite.uses(text, tuple((self.module(f) or "").split("::")), name)}

    def folders(self, path: str) -> list[str]:
        """The folder each crate that names `path`'s module again keeps for it, the nearest over
        that name that exists: where the tests stayed when the module left that crate."""
        out = set()
        for directory, name in self.spelled(path):
            over = (f"{directory}/src/{'/'.join(name[:n])}/" for n in range(len(name), 0, -1))
            out.update([next((o for o in over if any(f.startswith(o) for f in self.sources)), None)])
        return sorted(out - {None})

    def across(self, path: str, shared: set[str]) -> set[str]:
        """The files of other crates that reach by path what `path` defines; `shared`, the names
        of its items that other files define too."""
        crate, module = self.members[gate_readers.member_of(path, self.members)], self.module(path)
        if not shared or module is None or crate == gate_suite.ROOT_PACKAGE:
            return set()
        target, folder = tuple(module.split("::")), path.endswith("/mod.rs")
        library = crate.replace("-", "_")
        roots = {(library,), (gate_suite.ROOT_PACKAGE, library.removeprefix("rusty_"))}

        def reaches(names: tuple[str, ...], text: str) -> bool:
            rest = next((names[len(r):] for r in roots if names[:len(r)] == r), ())
            same = next((n for n, (a, b) in enumerate(zip(rest, target)) if a != b), min(len(rest), len(target)))
            if same == len(target) and not folder:
                return True
            item = rest[same] if len(rest) > same else None  # from the module, or one above that re-exports it
            return item in shared or item == "*" and any(says(name, text) for name in shared)

        return {f for f, text in self.sources.items()
                if (library in text or gate_suite.ROOT_PACKAGE in text)
                and self.members[gate_readers.member_of(f, self.members)] != crate
                and any(reaches(names, text) for first in (library, gate_suite.ROOT_PACKAGE)
                        for names in rooted(text).get(first, ()))}

    def namers(self, path: str) -> tuple[set[str], list[str]]:
        """The files that name `path`, and the names (or module) too widely used to follow."""
        text = self.sources.get(path, "")
        exported = items(EXPORT, text)
        groups = {name: {f for f, t in self.sources.items() if f != path and says(name, t)}
                  for name in exported if self.count[name] == 1}
        groups |= {name: groups.get(name, set()) | {f for f, t in self.sources.items() if scripted(name, t)}
                   for name in lua_names(path, text) if self.lua[name] == 1}
        groups[self.module(path) or path] = self.through(path)
        groups[f"{path} from other crates"] = self.across(path, {n for n in exported if self.count[n] > 1})
        groups[f"{path} by another crate's name for it"] = self.aliased(path)
        if started := binary(path):
            groups[started] = {f for f, t in self.sources.items() if f.startswith("tests/")
                               and any((a or b).replace("-", "_") == started
                                       for a, b in BINARY.findall(gate_readers.code(t)))}
        wide = sorted(name for name, files in groups.items() if len(files) > WIDEST)
        return set().union(*(files for name, files in groups.items() if name not in wide)), wide


_LAST: list[Names] = []


def of(members: dict[str, str], sources: dict[str, str]) -> Names:
    """The names of `sources`, kept for the last ones asked about: counting them takes a second."""
    if not (_LAST and _LAST[0].sources is sources and _LAST[0].members == members):
        _LAST[:] = [Names(members, sources)]
    return _LAST[0]
