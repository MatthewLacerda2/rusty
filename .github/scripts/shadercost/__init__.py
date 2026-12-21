"""`make shader-cost`'s table: parse the binary's rows, set two against each other, print.

A signal, never a gate: a shader that doubles is the warning that a change needs a
desktop measurement before it merges. The `shader-cost` binary prints one row per
entry point (`shader`, `entry`, `instructions`, `inlined`, tab-separated); a
function a shader calls twice is one function in the module and two copies once a
driver inlines it, so `inlined` is the column a double-inlined ray walk moves.
Either column growing past `FLAG` (10%) flags the row.
"""

from __future__ import annotations

FLAG = 0.10
# The two shaders the renderer assembles in code: their text is the head's code for both trees.
ASSEMBLED = ("postfx/composite (assembled)", "postfx/lut_bake (assembled)")
NOT_COMPARED = "not compared (assembled by the head's code)"


def parse(text: str) -> tuple[dict[tuple[str, str], tuple[int, int]], dict[str, str]]:
    """`({(shader, entry): (instructions, inlined)}, {shader: reason})` from the binary's stdout.

    A `failed<TAB>shader<TAB>reason` line is a shader that did not measure."""
    rows, failed = {}, {}
    for line in text.splitlines():
        parts = line.split("\t")
        if len(parts) == 4:
            rows[(parts[0], parts[1])] = (int(parts[2]), int(parts[3]))
        elif len(parts) == 3 and parts[0] == "failed":
            failed[parts[1]] = parts[2]
    return rows, failed


def grew(before: int, after: int) -> bool:
    """Whether `after` is more than `FLAG` over `before` (a new, non-empty row counts)."""
    return after > before * (1 + FLAG) if before else after > 0


def pct(before: int, after: int) -> str:
    return "new" if not before else f"{(after - before) / before:+.0%}"


def table(rows) -> str:
    """One shader's rows, one table: `rows` is `[(shader, entry, instructions, inlined)]`."""
    out = ["| shader | entry | instructions | inlined |", "|---|---|--:|--:|"]
    out += [f"| {s} | {e} | {i} | {n} |" for s, e, i, n in rows]
    return "\n".join(out)


def compare(base: dict, head: dict, base_failed: dict | None = None,
            head_failed: dict | None = None, skip: frozenset | set = frozenset()) -> tuple[str, list[str]]:
    """The two tables side by side, and the flagged rows alone (each a table line).

    A row in only one tree is `new` or `gone`, unless its shader failed to measure in
    the tree that lacks it: that reads `failed (head)` or `failed (base)`, counted in
    the last line, never as a shader that appeared or went. Changed rows are listed,
    unchanged ones are counted, so the table stays what moved. A shader in `skip` is listed
    as `not compared` and counted, never flagged: its two sides are one tree's text. One that
    failed to measure is a failure first."""
    base_failed, head_failed = base_failed or {}, head_failed or {}
    head_row = "| shader | entry | instr base | instr head | inlined base | inlined head | change | |"
    lines, flagged, same, failures, skipped = [], [], 0, 0, 0
    keys = set(base) | set(head)
    for key in sorted(keys):
        (bi, bn), (hi, hn) = base.get(key, (0, 0)), head.get(key, (0, 0))
        failed = ("failed (head)" if key[0] in head_failed and key not in head
                  else "failed (base)" if key[0] in base_failed and key not in base else "")
        if key[0] in skip and not failed:
            lines.append(f"| {key[0]} | {key[1]} | {bi} | {hi} | {bn} | {hn} | {NOT_COMPARED} | |")
            skipped += 1
            continue
        if (bi, bn) == (hi, hn) and not failed:
            same += 1
            continue
        flag = not failed and (grew(bi, hi) or grew(bn, hn))
        what = failed or ("gone" if key not in head else pct(bn, hn))
        line = f"| {key[0]} | {key[1]} | {bi} | {hi} | {bn} | {hn} | {what} | {'**flag**' if flag else ''} |"
        failures += bool(failed)
        lines.append(line)
        if flag:
            flagged.append(line)
    for side, bad in (("head", head_failed), ("base", base_failed)):
        for shader in sorted(s for s in bad if not any(k[0] == s for k in keys)):
            lines.append(f"| {shader} | | | | | | failed ({side}) | |")
            failures += 1
    out = [head_row, "|---|---|--:|--:|--:|--:|--:|---|", *lines]
    out.append(f"\n{same} entry points unchanged, {len(lines) - failures - skipped} changed, {len(flagged)} flagged "
               f"(grew past {FLAG:.0%} in instructions or inlined), {failures} failed to measure"
               + (f", {skipped} not compared (the Rust assembling them changed: the PR says why they are fine)."
                  if skipped else "."))
    reasons = [f"- {side}: {s}: {why}" for side, bad in (("head", head_failed), ("base", base_failed))
               for s, why in sorted(bad.items())]
    return "\n".join(out + (["", "Failed to measure:", *reasons] if reasons else [])), flagged
