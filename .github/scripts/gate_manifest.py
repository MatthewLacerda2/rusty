"""What a change to a `Cargo.toml` can break, for the gate plan (`gate_plan.py`, #3329).

Both sides are parsed and compared, so a comment or a reordering adds nothing. A member whose
own `[dependencies]`, `[dev-dependencies]` or `[features]` differ runs its tests and those of the
crates that depend on it, by the workspace's manifests. In the root's, a member's own
`[profile.<any>.package.<member>]` whose `opt-level` or `debug` differ runs that member's tests
alone: the two change how fast it runs and what a backtrace shows, not what it computes. What
the tables may say, `tests/test_dev_profile.py` holds, in `quick-gates`. Everything else runs
everything, and so does `Cargo.lock` (`gate_plan.FALLBACK` holds that): the rest of the root's
manifest (a profile's own keys, `"*"`, an outside crate's table, a spec that is not a member's
plain name, any other key of a member's), a member added or
removed, any other table of a member, a side that cannot be read, and **what an outside crate is
asked to build** (its `features`, `default-features`, a `crate/feature` in `[features]`). Cargo
unifies features over the whole build, so that reaches crates that do not depend on the one
edited. The same request to a sibling reaches that sibling's dependents, which run too. Stdlib only.
"""

from __future__ import annotations

import tomllib
from pathlib import Path

import fuzz_gate
import gate_config

LOCK = "Cargo.lock"
MANIFEST = "Cargo.toml"
TABLES = ("dependencies", "dev-dependencies")
#: The keys of a dependency entry that are compared; a change to any other is not understood.
ASKS = ("features", "default-features")
KNOWN = {"workspace", "optional", *ASKS}
#: The keys of a member's profile table that do not change what it computes.
SPEED = {"opt-level", "debug"}


def parsed(text: str | None) -> dict | None:
    if text is None:
        return None
    try:
        return tomllib.loads(text)
    except tomllib.TOMLDecodeError:
        return None


def asked(entry: dict) -> tuple:
    """What a dependency entry asks the dependency to build, its list's order aside."""
    return tuple(sorted(entry.get("features", []))), entry.get("default-features")


def seeds(old: dict, new: dict, crate: str, members: set[str]) -> set[str] | None:
    """The members whose build a change from `old` to `new`, `crate`'s manifest, reaches;
    empty when the two say the same, `None` when everything has to run."""
    if any(old.get(k) != new.get(k) for k in (old.keys() | new.keys()) - {*TABLES, "features"}):
        return None
    out: set[str] = set()
    for table in TABLES:
        before, after = old.get(table, {}), new.get(table, {})
        for name in before.keys() | after.keys():
            a, b = before.get(name), after.get(name)
            if a == b:
                continue
            if not all(isinstance(e, dict) for e in (a, b) if e is not None):
                return None  # a version of its own, not the workspace's
            a, b = a or {}, b or {}
            if any(a.get(k) != b.get(k) for k in (a.keys() | b.keys()) - KNOWN if a and b):
                return None
            if not (a and b) and (a or b).keys() - KNOWN:
                return None
            if asked(a) != asked(b):
                if name not in members:
                    return None
                out.add(name)
            if a.keys() ^ b.keys() or a.get("optional") != b.get("optional"):
                out.add(crate)
    before, after = old.get("features", {}), new.get("features", {})
    for feature in before.keys() | after.keys():
        for item in set(before.get(feature, [])) ^ set(after.get(feature, [])):
            if "/" in item:
                of = item.split("/", 1)[0].removesuffix("?")
                if of not in members:
                    return None
                out.add(of)
            out.add(crate)
        if (feature in before) != (feature in after):
            out.add(crate)
    return out


def split_speeds(manifest: dict, members: set[str]) -> tuple[dict, dict[tuple[str, str], dict]]:
    """The root's manifest without its members' `SPEED` keys, and those keys by (profile, member).
    A table left with nothing says nothing, so it is dropped: one added or removed for its
    speed alone leaves the rest the same."""
    speeds, profiles = {}, {}
    for profile, table in manifest.get("profile", {}).items():
        packages = {}
        for name, keys in table.get("package", {}).items():
            if name in members:
                speeds[profile, name] = {k: v for k, v in keys.items() if k in SPEED}
                keys = {k: v for k, v in keys.items() if k not in SPEED}
            if keys or name not in members:
                packages[name] = keys
        rest = {k: v for k, v in table.items() if k != "package"}
        if packages:
            rest["package"] = packages
        if rest:
            profiles[profile] = rest
    return {**manifest, "profile": profiles}, speeds


def sped(old: dict, new: dict, members: set[str]) -> set[str] | None:
    """The members whose speed alone the change to the root's manifest sets; `None` when it
    holds anything else."""
    (rest, before), (other, after) = split_speeds(old, members), split_speeds(new, members)
    if rest != other:
        return None
    return {key[1] for key in before.keys() | after.keys() if before.get(key, {}) != after.get(key, {})}


def edges(manifest: dict) -> tuple[set[str], set[str]]:
    """The packages a manifest names: those its library links, and those only its tests do."""
    linked, tested = set(), set()
    for scope in [manifest, *manifest.get("target", {}).values()]:
        for table, into in (("dependencies", linked), ("build-dependencies", linked), ("dev-dependencies", tested)):
            for name, entry in scope.get(table, {}).items():
                into.add(entry.get("package", name) if isinstance(entry, dict) else name)
    return linked, tested


def dependents(start: set[str], graph: dict[str, tuple[set[str], set[str]]]) -> set[str]:
    """`start`, every crate that links one of them however far up, and every crate whose own
    tests use one of those."""
    out = set(start)
    while more := {c for c, (linked, _) in graph.items() if linked & out} - out:
        out |= more
    return out | {c for c, (_, tested) in graph.items() if tested & out}


def workspace(members: dict[str, str], root: Path) -> dict | None:
    """Crate → `edges` of its manifest; `None` when one cannot be read."""
    out = {}
    for directory, name in members.items():
        try:
            manifest = parsed((root / directory / MANIFEST).read_text(encoding="utf-8"))
        except (OSError, UnicodeDecodeError):
            manifest = None
        if manifest is None:
            return None
        out[name] = edges(manifest)
    return out


def runs(path: str, old: str | None, new: str | None, members: dict[str, str],
         graph: dict) -> set[str] | None:
    """The crates whose tests the change to the manifest at `path` runs; `None`, everything."""
    a, b = parsed(old), parsed(new)
    directory = path.removesuffix(MANIFEST).rstrip("/")
    if a is None or b is None or directory not in members:
        return None
    if a == b:
        return set()
    try:
        if not directory:  # the root's: its own features and the workspace's tables run everything
            return sped(a, b, set(members.values()))
        start = seeds(a, b, members[directory], set(members.values()))
    except (AttributeError, TypeError):  # not the shape of a manifest
        return None
    return None if start is None else dependents(start, graph)


def changes(paths: list[str], members: dict[str, str], against: str | None = None,
            root: Path = fuzz_gate.ROOT) -> dict[str, set[str]]:
    """Each changed manifest of `paths` the plan can narrow → the crates it runs (none: it adds
    nothing). One left out runs everything. With the lock changed, so does the diff."""
    found = [p for p in paths if p.rsplit("/", 1)[-1] == MANIFEST]
    if not found or LOCK in paths:
        return {}
    graph = workspace(members, root)
    if graph is None:
        return {}
    out = {p: runs(p, *gate_config.sides(p, against, root), members, graph) for p in found}
    return {p: crates for p, crates in out.items() if crates is not None}
