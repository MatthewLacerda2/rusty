"""What a Rust file is, read from how it is declared (#3121).

524 files under `crates/` held a test and had no test file's name, so a fix whose
test was in one was refused (#3102: `ssil/gpu/highlight.rs`, a module of a
`#[cfg(test)] mod gpu;`). A file reached only through such a `mod` is built for
tests alone, and so is every file below it: none of it can bring the fix along.

`read(path)` is the caller's: the file's text at the pull request's head, `None`
when there is no such file.
"""

from __future__ import annotations

import posixpath
import re
from pathlib import PurePosixPath
from typing import Callable, Iterator

Read = Callable[[str], "str | None"]

MOD = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;")
PATH = re.compile(r'\bpath\s*=\s*"([^"]+)"')
INNER_CFG = re.compile(r"^#!\[cfg\((.*)\)\]", re.M)
OUTER_CFG = re.compile(r"^\s*#\[cfg\((.*)\)\]")


def resolves_to(declaring: str, name: str, path: str) -> bool:
    """Whether a plain `mod <name>;` in the file at `declaring` names the file at
    `path`, by Rust's rules: beside a `mod.rs`, `lib.rs` or `main.rs` it is
    `<dir>/<name>.rs` or `<dir>/<name>/mod.rs`; beside any other `foo.rs` it is
    `<dir>/foo/<name>.rs` or `<dir>/foo/<name>/mod.rs`."""
    d = PurePosixPath(declaring)
    folder = d.parent if d.name in ("mod.rs", "lib.rs", "main.rs") else d.parent / d.stem
    return PurePosixPath(path) in (folder / f"{name}.rs", folder / name / "mod.rs")


def mods(text: str) -> Iterator[tuple[str, list[str]]]:
    """Each `mod <name>;` of a file: the name, and the attribute lines above it with
    the `mod` line itself. The comments among them are left out: they are no part of
    the declaration, and a `//!` cannot be copied below another item."""
    lines = text.splitlines()
    for i, line in enumerate(lines):
        mod = MOD.match(line)
        if not mod:
            continue
        top = i
        while top > 0 and lines[top - 1].strip().startswith(("#[", "//")):
            top -= 1
        yield mod.group(1), [a for a in lines[top:i] if a.strip().startswith("#[")] + [line]


def needs_test(cfg: str) -> bool:
    """Whether a `cfg(..)` predicate holds only in a test build: `test`, or an
    `all(..)` one of whose own arguments does. `any(test, ..)` and `not(..)` do not."""
    cfg = cfg.strip()
    if cfg == "test":
        return True
    if not (cfg.startswith("all(") and cfg.endswith(")")):
        return False
    args, depth = [""], 0
    for ch in cfg[4:-1]:
        depth += {"(": 1, ")": -1}.get(ch, 0)
        if ch == "," and depth == 0:
            args.append("")
        else:
            args[-1] += ch
    return any(needs_test(a) for a in args)


def gated(attrs: list[str]) -> bool:
    return any((m := OUTER_CFG.match(a)) and needs_test(m.group(1)) for a in attrs)


def declares(declaring: str, name: str, attrs: list[str], path: str) -> bool:
    """Whether the `mod <name>;` under `attrs` in the file at `declaring` names the
    file at `path`: by its `#[path]`, read from `declaring`'s folder, else by
    [`resolves_to`]."""
    for attr in attrs:
        if (named := PATH.search(attr)):
            at = posixpath.normpath(posixpath.join(posixpath.dirname(declaring), named.group(1)))
            if at == path:
                return True
            if "cfg_attr" not in attr:
                return False
    return resolves_to(declaring, name, path)


def _candidates(path: str) -> list[str]:
    """The files whose plain `mod` can name `path`."""
    p = PurePosixPath(path)
    home = p.parent.parent if p.name == "mod.rs" else p.parent
    found = [str(home / root) for root in ("mod.rs", "lib.rs", "main.rs")]
    if home.name:
        found.append(str(home.parent / f"{home.name}.rs"))
    return [c for c in found if c != path]


def test_only(read: Read, path: str, pathed: dict[str, list[str]], seen: frozenset[str] = frozenset()) -> bool:
    """Whether only a test build reaches the file at `path`: every `mod` that
    declares it is `#[cfg(test)]` or sits in such a file. `pathed` are, by file
    name, the files whose `path = "..."` attribute names it, which declare from
    anywhere. A crate's root, or a file no `mod` names, is not."""
    text = read(path)
    if text is None or path in seen:
        return False
    if any(needs_test(cfg) for cfg in INNER_CFG.findall(text)):
        return True
    found = []
    for declaring in dict.fromkeys(_candidates(path) + pathed.get(PurePosixPath(path).name, [])):
        for name, lines in mods(read(declaring) or ""):
            if declares(declaring, name, lines[:-1], path):
                found.append((declaring, gated(lines[:-1])))
    return bool(found) and all(g or test_only(read, d, pathed, seen | {path}) for d, g in found)
