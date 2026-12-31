#!/usr/bin/env python3
"""Which tests reach a changed type only through a Lua call, for the gate plan (`gate_plan.py`).

`Lighting.ApplySky(SKY)` decodes a `Sky`, so a field added to `Sky` can turn the test that
makes that call red, and the test names no Rust item and no path (#3323: it did, and the plan
skipped it). The chain is **found, not listed**:

1. **The changed types** (`changes`): each `struct`, `enum` or `type` of a changed `.rs` whose
   declaration, attributes included, differs from the old side. A change that moves no
   declaration (a function's body) changes no type. With no old side (a new file, or a base
   the checkout does not hold, which the plan says) every type counts as changed. A serde type that holds a changed one is
   changed with it (`holders`): a table decodes into the whole of it.
2. **The functions of the Lua API that reach one**: those of `crates/script/src/api/` whose
   code says it, or calls a function of `crates/edit/src/authoring/` that does.
3. **The names they register**: the capitalised literals of a function that registers
   (`put`, `create_function`, a `register_…` call; its file's constant list when it holds
   none), under the namespace its file, its folder's `mod.rs` or its caller sets. A name built with `format!` or `concat!` cannot be read: the
   whole namespace's callers run. A function that registers nothing is followed to its callers
   in the API.
4. **The tests whose string literals say one** (`Lighting.ApplySky`). A call that sits in a
   `.lua` file a test loads is not seen, nor a type only a macro puts in its holder
   (`snyder`'s `catalog!` makes `OpKind`).

A type that more than `WIDEST` API files reach (`Scene`) is one everything goes through: it is
not followed, as `gate_names.py` leaves such a name to the smoke set. Pure over the sources
and the old sides it is given. Stdlib only.
"""

from __future__ import annotations

import re
from functools import lru_cache
from pathlib import Path

import fuzz_gate
import gate_config
import gate_modules
import gate_names
import gate_readers
from gate_readers import Reader

API = gate_names.LUA_API
AUTHORING = "crates/edit/src/authoring/"
WIDEST = gate_names.WIDEST
DECLARED = re.compile(r"\b(?:struct|enum|type)\s+([A-Z]\w*)")
ATTRIBUTES = re.compile(r"(?:#\[(?:[^\[\]]|\[(?:[^\[\]]|\[[^\[\]]*\])*\])*\]\s*|pub(?:\([^)]*\))?\s+)*$")
FN = re.compile(r"\bfn\s+(\w+)")
SERDE = re.compile(r"\b(?:Des|S)erialize\b")
REGISTERS = re.compile(r"\bput\w*\s*\(|\bcreate_function\w*\b|\bregister\w*\s*!?\s*\(")
#: A name no literal holds: one built, or passed in.
BUILT = re.compile(r'\b(?:format|concat)!\s*\(\s*"(?:(?:Get|Set)\w*|\w*\{\w*\}\w*"|(?:Get|Set)")'
                   r'|\bput\s*\(\s*[^,()]+,\s*(?![\s"])')
NAME = re.compile(r'^"([A-Z]\w+)"$')
LIST = re.compile(r"\bconst\s+\w+\s*:\s*&?\[\s*&(?:'static\s+)?str\b[^\]]*\]\s*=\s*&?\[([^\]]*)\]")
NAMESPACE = re.compile(r'(?:\bglobals(?:\(\))?\s*\.set|global_table|rust_halves)\s*\(\s*(?:lua\s*,\s*)?"([A-Z]\w+)"'
                       r'|\bconst\s+NS\s*:\s*&str\s*=\s*"([A-Z]\w+)"')


@lru_cache(maxsize=None)
def masked(text: str) -> str:
    """The source with comments blanked and strings filled, every position kept."""
    def fill(m: re.Match) -> str:
        return " " * len(m[0]) if m["comment"] else '"' + "_" * (len(m[0]) - 2) + '"'
    return gate_readers.TOKEN.sub(fill, text)


def body_end(mask: str, start: int) -> int:
    """Where the item starting at `start` ends: its closing brace, or a `;` before any."""
    depth = braces = 0
    for at in range(start, len(mask)):
        c = mask[at]
        if c in "([":
            depth += 1
        elif c in ")]":
            depth -= 1
        elif c == "{":
            braces += 1
        elif c == "}":
            braces -= 1
            if braces <= 0:
                return at + 1
        elif c == ";" and not depth and not braces:
            return at + 1
    return len(mask)


@lru_cache(maxsize=None)
def declarations(text: str) -> dict[str, str]:
    """Each type the source declares → its declaration with its attributes, layout aside."""
    mask = masked(text)
    out: dict[str, str] = {}
    for m in DECLARED.finditer(mask):
        start = ATTRIBUTES.search(mask, max(0, m.start() - 2000), m.start()).start()
        said = gate_readers.code(text[start:body_end(mask, m.start())])
        out[m[1]] = out.get(m[1], "") + " ".join(said.split())
    return out


def changed(old: str | None, new: str | None) -> set[str]:
    """The types `new` declares otherwise than `old` did; all of them with no old side (a new
    file, or one git cannot read), since a missing side runs more, never less. A type that is
    gone names no one the compiler would not find."""
    if new is None:
        return set()
    before = declarations(old) if old is not None else {}
    return {name for name, said in declarations(new).items() if before.get(name) != said}


def seen_outside(path: str, name: str, text: str) -> bool:
    """Whether the Lua chain can name the type: a private one, only from the API or its ops."""
    return path.startswith((API, AUTHORING)) or declarations(text).get(name, "").startswith(("pub ", "#")) \
        and re.search(rf"\bpub\s+(?:struct|enum|type)\s+{name}\b", masked(text)) is not None


def source(path: str) -> bool:
    return path.endswith(".rs") and not gate_readers.is_test_file(path)


def unread(paths: list[str], against: str | None = None, root: Path = fuzz_gate.ROOT) -> str | None:
    """What the plan says when no old side of a changed source can be read."""
    if not any(map(source, paths)) or gate_config.base_of(against, root):
        return None
    return ("the old side of the changed sources cannot be read (the base commit is not here), "
            "so every type they declare is followed through Lua")


def changes(paths: list[str], against: str | None = None, root: Path = fuzz_gate.ROOT) -> dict[str, set[str]]:
    """Each changed source of `paths` → the types whose declaration it changes."""
    found = {p: changed(*gate_config.sides(p, against, root)) for p in paths
             if source(p)}
    return {p: types for p, types in found.items() if types}


def holders(path: str, types: set[str], names: gate_names.Names) -> dict[str, list[str]]:
    """`types` of the file `path` and every serde type that holds one, however far, each with
    the files that declare it."""
    text = names.sources.get(path, "")
    private = {name for name in types if not seen_outside(path, name, text)}  # its serde form is held here
    out = {name: [path] for name in types}
    todo = list(out)
    while todo:
        name = todo.pop()
        word = re.compile(rf"\b{name}\b")
        for file, text in names.sources.items():
            if name not in text or name in private and file != path or not means(file, name, out[name], names):
                continue
            for holder, said in declarations(text).items():
                if holder != name and SERDE.search(said) and word.search(said):
                    if holder not in out:
                        out[holder] = []
                        todo.append(holder)
                    if file not in out[holder]:
                        out[holder].append(file)
    return {name: homes for name, homes in out.items() if name not in private}


@lru_cache(maxsize=None)
def functions(text: str) -> tuple[tuple[str, str, str], ...]:
    """Each function outside the source's test block: its name, its code as names alone,
    and its code with its strings."""
    mask = masked(text)
    test = gate_readers.TEST_MOD.search(mask)
    out, past = [], 0
    for m in FN.finditer(mask, 0, test.start() if test else len(mask)):
        if m.start() < past:
            continue
        past = body_end(mask, m.start())
        out.append((m[1], mask[m.start():past], gate_readers.code(text[m.start():past])))
    return tuple(out)


def stem(path: str) -> str:
    return path.removesuffix("/mod.rs").removesuffix(".rs").rsplit("/", 1)[-1]


def under(folder: str, sources: dict[str, str]) -> dict[str, str]:
    return {f: t for f, t in sources.items() if f.startswith(folder) and not gate_readers.is_test_file(f)}


def calls(name: str, at: str, file: str, mask: str, api: dict[str, str]) -> bool:
    """Whether the code `mask` of `file` calls the function `name` of the file `at`: by its
    module's path, or bare where it is its own file or the only `name` there is."""
    if re.search(rf"\b{stem(at)}::(?:\{{[^}}]*\b)?{name}\b", mask):
        return True
    only = file == at or sum(fn == name for text in api.values() for fn, _, _ in functions(text)) == 1
    return only and re.search(rf"(?<![.:\w]){name}\s*\(", mask) is not None


def means(file: str, name: str, homes: list[str], names: gate_names.Names) -> bool:
    """Whether `name` in `file` is the type `homes` declare: the only one of that name, or the
    one the file's paths lead to."""
    if names.count[name] <= len(homes) or file in homes:
        return True
    if name in declarations(names.sources[file]):
        return False
    crates = {names.members[gate_readers.member_of(h, names.members)] for h in homes}
    if names.members[gate_readers.member_of(file, names.members)] in crates:
        return True
    roots = {crate.replace("-", "_") for crate in crates}
    roots |= {root.removeprefix("rusty_") for root in roots}
    return any(path[-1] == name and roots & set(path[:2]) for path in gate_names.resolved(names.sources[file]))


def modules(path: str) -> list[str]:
    """The op's module and those over it: a re-export is called through one of them."""
    return path.removeprefix(AUTHORING).removesuffix("/mod.rs").removesuffix(".rs").split("/")


def listed(text: str) -> set[str]:
    """The names a file's constant lists hold, which a function registers in a loop."""
    return {name for items in LIST.findall(gate_readers.code(text)) for name in re.findall(r'"([A-Z]\w+)"', items)}


def reaching(types: dict[str, list[str]], names: gate_names.Names) -> list[tuple[str, str]]:
    """The API's functions, as (file, name), that reach one of `types` (name → its files)."""
    sources = names.sources
    api, authoring = under(API, sources), under(AUTHORING, sources)
    out: dict[tuple[str, str], None] = {}
    for name, homes in sorted(types.items()):
        word = re.compile(rf"\b{name}\b")
        ops = [(f, fn) for f, text in authoring.items() if name in text and means(f, name, homes, names)
               for fn, mask, _ in functions(text) if word.search(mask)]
        here = [(file, fn) for file, text in api.items() for fn, mask, _ in functions(text)
                if word.search(mask) and means(file, name, homes, names) or any(re.search(rf"\b{op}\b\s*\(", mask) and any(m in text for m in modules(at))
                                            for at, op in ops)]
        if len({file for file, _ in here}) <= WIDEST:
            out.update(dict.fromkeys(here))
    return list(out)


def built(mask: str, strings: str, helpers: set[str]) -> bool:
    """Whether a registering function registers a name its literals do not hold."""
    return BUILT.search(strings) is not None or any(
        re.search(rf"\b{h}\b\s*!?\s*\(", mask) for h in helpers)


def namespaces(file: str, api: dict[str, str], seen: frozenset[str] = frozenset()) -> set[str]:
    """The Lua tables `file` registers into: its own, its folder's, or its callers'."""
    at = file
    while at.startswith(API) and at != f"{API}mod.rs":
        code = gate_readers.code(api.get(at, ""))
        test = gate_readers.TEST_MOD.search(code)
        found = {a or b for a, b in NAMESPACE.findall(code[:test.start()] if test else code)}
        if found:
            return found
        folder = at.removesuffix("/mod.rs").rsplit("/", 1)[0]
        at = f"{folder}/mod.rs" if f"{folder}/mod.rs" != at else f"{API}mod.rs"
    use = re.compile(rf"\b{stem(file)}::\w+\s*\(")
    out: set[str] = set()
    for other, text in api.items():
        if other not in seen and other != file and other != f"{API}mod.rs" and use.search(masked(text)):
            out |= namespaces(other, api, seen | {file})
    return out


def registered(types: dict[str, list[str]], names: gate_names.Names) -> set[tuple[str, str]]:
    """What a script calls to reach one of `types`: (namespace, name), the name `""` for the
    whole namespace, the namespace `""` where none is found."""
    api = under(API, names.sources)
    helpers: set[str] = set()  # the registering helpers that build names
    for text in api.values():
        for name, mask, strings in functions(text):
            if name.startswith("register_") and BUILT.search(strings):
                helpers.add(name)
    helpers |= {m for text in api.values() for m in re.findall(r"macro_rules!\s*(register\w*)", masked(text))}
    todo, seen, out = reaching(types, names), set(), set()
    while todo:
        file, function = todo.pop()
        if (file, function) in seen:
            continue
        seen.add((file, function))
        mask, strings = next((m, s) for n, m, s in functions(api[file]) if n == function)
        signature = mask.find("{")
        if REGISTERS.search(mask, max(signature, 0)):
            found = {m[1] for _, s in gate_readers.literals(strings) if (m := NAME.match(s))}
            tables = namespaces(file, api) or {""}
            found = found - tables or listed(api[file])
            if built(mask[signature:], strings, helpers - {function}):
                found = {""}
            out |= {(table, name) for table in tables for name in found if table or name}
        else:
            todo += [(f, fn) for f, text in api.items() for fn, m, _ in functions(text)
                     if (f, fn) != (file, function) and calls(function, file, f, m[max(m.find("{"), 0):], api)]
    return out


def call(table: str, name: str) -> str:
    if not table:
        return rf"[.:]{name}\b"
    return rf"(?<![\w.]){table}\s*[.:]\s*" + (rf"{name}\b" if name else r"[A-Z]\w*")


def tests(path: str, types: set[str], names: gate_names.Names) -> list[Reader] | None:
    """The tests that reach one of `types`, declared in `path`, through Lua; `None`: a shared test helper that
    makes such a call is used too widely to follow."""
    called = registered(holders(path, types, names), names)
    if not called:
        return []
    pattern = re.compile("|".join(sorted(call(*c) for c in called)))
    words = {name or table for table, name in called}
    out: list[Reader] = []
    for file, text in sorted(names.sources.items()):
        if not any(word in text for word in words):
            continue
        source = gate_readers.code(text)
        at = [start for start, s in gate_readers.literals(source) if pattern.search(s)]
        block = gate_readers.TEST_MOD.search(source)
        if not at or not (gate_readers.is_test_file(file) or block and max(at) > block.start()):
            continue
        found = gate_modules.of_namer(file, names)
        if found is None:
            return None
        out += found
    return list(dict.fromkeys(out))
