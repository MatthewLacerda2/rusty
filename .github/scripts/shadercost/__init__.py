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


def parse(text: str) -> dict[tuple[str, str], tuple[int, int]]:
    """`{(shader, entry): (instructions, inlined)}` from the binary's stdout."""
    rows = {}
    for line in text.splitlines():
        parts = line.split("\t")
        if len(parts) == 4:
            rows[(parts[0], parts[1])] = (int(parts[2]), int(parts[3]))
    return rows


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


def compare(base: dict, head: dict) -> tuple[str, list[str]]:
    """The two tables side by side, and the flagged rows alone (each a table line).

    A row in only one tree is `new` or `gone`; changed rows are listed, unchanged
    ones are counted, so the table stays what moved."""
    head_row = "| shader | entry | instr base | instr head | inlined base | inlined head | change | |"
    lines, flagged, same = [], [], 0
    for key in sorted(set(base) | set(head)):
        (bi, bn), (hi, hn) = base.get(key, (0, 0)), head.get(key, (0, 0))
        if (bi, bn) == (hi, hn):
            same += 1
            continue
        flag = grew(bi, hi) or grew(bn, hn)
        what = "gone" if key not in head else pct(bn, hn)
        line = f"| {key[0]} | {key[1]} | {bi} | {hi} | {bn} | {hn} | {what} | {'**flag**' if flag else ''} |"
        lines.append(line)
        if flag:
            flagged.append(line)
    out = [head_row, "|---|---|--:|--:|--:|--:|--:|---|", *lines]
    out.append(f"\n{same} entry points unchanged, {len(lines)} changed, {len(flagged)} flagged "
               f"(grew past {FLAG:.0%} in instructions or inlined).")
    return "\n".join(out), flagged
