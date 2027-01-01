#!/usr/bin/env python3
"""`make scripts`: the tooling's own tests, a process a core, and what they read watched (#3372).

Run one module after another they took about 190 s, most of it spent reading the workspace's
sources and waiting on `git` and on clocks. So the test modules of each suite
([`gate_scripts.SUITES`]) are dealt to workers, each an interpreter of its own that keeps
what it has read: the plan's tests stay on one worker ([`TOGETHER`]), since each of its
modules reads the same sources. A worker that dies, a module that cannot be imported and a
suite that holds no test are failures, never fewer tests.

**Every file a test opens in the repository is watched** (an audit hook), and one that
`gate_scripts.py` would not place fails the run: the plan runs these tests only for what it
knows they read, so a test that reads something more has to say so, `# reads: <path>`.
What a child process reads is not seen.

    run_tests.py                 every suite
    run_tests.py <word>...       the modules whose name holds a word
"""

from __future__ import annotations

import io
import json
import os
import queue
import subprocess
import sys
import threading
import time
import unittest
from pathlib import Path

import gate_scripts

ROOT = gate_scripts.ROOT
#: Modules one worker takes as a lot, by the start of their name: they share what they load.
TOGETHER = ("tests.gate_plan.", "tests.ci_plan.")
SLOWEST = 5
SHOWN = 6  # the paths a message names


def modules(suite: str, root: Path = ROOT) -> list[str]:
    top = root / suite
    return [".".join(f.relative_to(top).with_suffix("").parts) for f in sorted((top / "tests").rglob("test_*.py"))]


def lots(names: list[str]) -> list[list[str]]:
    """What the workers take, one lot at a time: the big lots first, so none is left for the end."""
    groups = [[n for n in names if n.startswith(start)] for start in TOGETHER]
    return [g for g in groups if g] + [[n] for n in names if not n.startswith(TOGETHER)]


def repo_path(path: object, root: str = f"{ROOT}/") -> str | None:
    """The committed-looking file an `open` names, by its path in the repository."""
    if not isinstance(path, (str, os.PathLike)):
        return None
    full = os.path.abspath(os.fspath(path))
    inside = full.removeprefix(root)
    hidden = inside == ".git" or inside.startswith((".git/", "target/", ".claude/worktrees/")) or "__pycache__" in inside
    return None if not isinstance(full, str) or inside == full or hidden else inside


def swept(frame) -> bool:
    """Whether the call came from a function that reads a whole tree."""
    while frame:
        if (os.path.basename(frame.f_code.co_filename), frame.f_code.co_name) in gate_scripts.SWEEPS:
            return True
        frame = frame.f_back
    return False


def work(suite: str) -> None:
    """A worker: a JSON lot of module names a line in, a JSON result for each module out."""
    out = os.fdopen(os.dup(1), "w")
    os.dup2(2, 1)  # what a test prints past unittest's buffer never mixes with the results
    sys.path[0] = str(ROOT / suite)
    os.chdir(ROOT)
    opened: set[str] = set()

    def watch(event: str, args: tuple) -> None:
        if event == "open" and (path := repo_path(args[0])) and path not in opened and not swept(sys._getframe(1)):
            opened.add(path)

    sys.addaudithook(watch)
    for line in sys.stdin:
        for name in json.loads(line):
            opened.clear()
            started, said = time.monotonic(), io.StringIO()
            tests = unittest.defaultTestLoader.loadTestsFromName(name)
            result = unittest.TextTestRunner(stream=said, buffer=True).run(tests)
            read = sorted(p for p in opened if (ROOT / p).is_file())
            print(json.dumps({"module": name, "ran": result.testsRun, "ok": result.wasSuccessful(), "said": said.getvalue(),
                              "seconds": time.monotonic() - started, "read": read}), file=out, flush=True)


def drive(suite: str, todo: "queue.SimpleQueue[list[str]]", results: list[dict]) -> None:
    """One worker's turn: lots until none is left. A lot it dies in is failed by name."""
    with subprocess.Popen([sys.executable, __file__, "--worker", suite], cwd=ROOT, text=True,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        while True:
            try:
                lot = todo.get_nowait()
            except queue.Empty:
                child.stdin.close()
                return
            try:
                child.stdin.write(json.dumps(lot) + "\n")
                child.stdin.flush()
            except BrokenPipeError:
                pass  # the read below says so
            for name in lot:
                line = child.stdout.readline()
                if not line:
                    results.append({"module": name, "ran": 0, "ok": False, "seconds": 0, "read": [],
                                    "said": f"{name}: its worker died before it answered\n"})
                    return
                results.append(json.loads(line))


def run(words: list[str]) -> list[dict]:
    results: list[dict] = []
    threads = []
    for suite in gate_scripts.SUITES:
        found = [n for n in modules(suite) if not words or any(w in n for w in words)]
        todo: queue.SimpleQueue[list[str]] = queue.SimpleQueue()
        for lot in lots(found):
            todo.put(lot)
        count = min(todo.qsize(), os.cpu_count() or 1)
        threads += [threading.Thread(target=drive, args=(suite, todo, results)) for _ in range(count)]
        if not found and not words:
            results.append({"module": suite, "ran": 0, "ok": False, "said": f"{suite}: no test found\n", "seconds": 0, "read": []})
        # A lot no worker was left to take (each died) is missing from the results: `report` says so.
        results += [{"module": name, "expected": True} for name in found]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    return results


def report(results: list[dict], tests: dict[str, str]) -> tuple[list[str], bool]:
    """The run in words, and whether it is green."""
    ran = [r for r in results if "ran" in r]
    missing = sorted({r["module"] for r in results if r.get("expected")} - {r["module"] for r in ran})
    lines = [r["said"].rstrip() for r in ran if not r["ok"]] + [f"{name}: never ran, its worker died" for name in missing]
    unknown = set(gate_scripts.unplaced({p for r in ran for p in r["read"]}, tests))
    for r in ran:
        if here := sorted(unknown & set(r["read"])):
            more = f" and {len(here) - SHOWN} more" if len(here) > SHOWN else ""
            lines.append(f"{r['module']} opens {', '.join(here[:SHOWN])}{more}, and the gate plan would not run it when"
                         " that changes: say so in the test's source, `# reads: <path>, ...` (gate_scripts.py)")
    green = not lines and sum(r["ran"] for r in ran) > 0
    slow = sorted(ran, key=lambda r: -r["seconds"])[:SLOWEST]
    lines.append("slowest: " + ", ".join(f"{r['module'].removeprefix('tests.')} {r['seconds']:.0f}s" for r in slow))
    lines.append(f"scripts: {sum(r['ran'] for r in ran)} tests of {len(ran)} modules, {'all green' if green else 'FAILED'}")
    return lines, green


def main(argv: list[str]) -> int:
    if argv[:1] == ["--worker"]:
        work(argv[1])
        return 0
    lines, green = report(run(argv), gate_scripts.load())
    print("\n".join(lines))
    return 0 if green else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
