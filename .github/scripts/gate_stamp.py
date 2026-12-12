#!/usr/bin/env python3
"""The stamps the gates write, and the ready-gate hook reads (#2787).

"A ready PR claims it passes" (root `CLAUDE.md`) was held by nothing: a coder
readied #2723 after a `make test` cut off by `timeout` at about 7,865 of 8,472
tests. So each gate verb that passes leaves a stamp, `target/gates/<gate>`, and
`.claude/hooks/ready-gate.sh` (`ready_gate.py`) refuses to ready a pull request
whose gates are not stamped at its head.

A stamp is one line, `<HEAD sha> clean|dirty`: the commit the gate ran on and
whether the tree held anything git does not (an edit, a new file). It holds no
time and nothing machine-specific. The state is taken when the gate *begins*
(`begin`, which also deletes the old stamp, so a gate that fails leaves none) and
the stamp is written when it passes (`end`) only if the state is the same then: a
commit or an edit made while it ran leaves no stamp, since the gate tested
neither tree.

    gate_stamp.py begin <gate>...         delete each stamp, note the state
    gate_stamp.py end <gate>...           stamp each begun gate, if the state held
    gate_stamp.py end-test <failed> <part>...
                                          `make test`'s parts: stamp `test-<part>`
                                          for each part no entry of `<failed>` names

`end` always exits 0: a gate's verdict is its own exit, never the stamp's.
Stdlib only.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DIR = ROOT / "target" / "gates"
PENDING = DIR / ".begun"


def git(*args: str) -> str | None:
    run = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)
    return run.stdout if run.returncode == 0 else None


def state() -> str | None:
    """`<HEAD sha> clean|dirty` for this checkout, or `None` when git cannot say."""
    head, status = git("rev-parse", "HEAD"), git("status", "--porcelain")
    if head is None or status is None:
        return None
    return f"{head.strip()} {'dirty' if status.strip() else 'clean'}"


def parse(text: str | None) -> tuple[str, bool] | None:
    """A stamp's (sha, clean), or `None` for a stamp that is missing or malformed."""
    parts = (text or "").split()
    if len(parts) != 2 or parts[1] not in ("clean", "dirty"):
        return None
    return parts[0], parts[1] == "clean"


def read(gate: str, where: Path = DIR) -> tuple[str, bool] | None:
    path = where / gate
    return parse(path.read_text()) if path.is_file() else None


def begin(gates: list[str], now: str | None) -> None:
    PENDING.mkdir(parents=True, exist_ok=True)
    for gate in gates:
        (DIR / gate).unlink(missing_ok=True)
        if now is None:
            (PENDING / gate).unlink(missing_ok=True)
        else:
            (PENDING / gate).write_text(now + "\n")


def end(gates: list[str], now: str | None) -> None:
    for gate in gates:
        pending = PENDING / gate
        noted = pending.read_text().strip() if pending.is_file() else None
        pending.unlink(missing_ok=True)
        if noted is not None and noted == now:
            DIR.mkdir(parents=True, exist_ok=True)
            (DIR / gate).write_text(noted + "\n")
        else:
            why = "git could not say" if now is None or noted is None else "the tree changed while it ran"
            print(f"gate-stamp: {gate} passed but is not stamped ({why}); the ready hook will ask for it again")


def passed_parts(failed: str, parts: list[str]) -> list[str]:
    """The parts of `make test` that no entry of its `failed` list names: an entry is
    the part's name, or its name and a run (`doc (dev)`)."""
    entries = [e.strip() for e in failed.split(",") if e.strip()]
    return [p for p in parts if not any(e == p or e.startswith(p + " ") for e in entries)]


def main(argv: list[str]) -> int:
    if not argv or argv[0] not in ("begin", "end", "end-test"):
        print(__doc__)
        return 2
    verb, args = argv[0], argv[1:]
    if verb == "begin":
        begin(args, state())
    elif verb == "end":
        end(args, state())
    else:
        failed, parts = (args[0], args[1:]) if args else ("", [])
        ok = passed_parts(failed, parts)
        end([f"test-{p}" for p in ok], state())
        for gone in sorted(set(parts) - set(ok)):
            (PENDING / f"test-{gone}").unlink(missing_ok=True)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
