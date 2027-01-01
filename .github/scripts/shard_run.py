#!/usr/bin/env python3
"""Run one shard of a nextest suite, dealt by time (`shards/deal.py`).

    shard_run.py --partition count:k/n cargo nextest run <flags> [-E <filterset>]

It lists the tests the command would run, deals them into `n` shards and runs the `k`th,
naming its tests in place of the filterset. Every shard deals the same listing, so the
shards together run each test once; it fails if the deal or nextest's reading of the
names says otherwise. A shard left with nothing passes.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys

from shards import deal, times

#: Flags of `nextest run` that `nextest list` has no use for or refuses.
RUN_ONLY = ("--no-tests",)
COUNT = re.compile(r"^count:([1-9]\d*)/([1-9]\d*)$")


def parse(argv: list[str]) -> tuple[int, int, list[str], list[str]]:
    """`(k, n, command without its filtersets, the filtersets as `-E` pairs)`."""
    spec = COUNT.match(argv[1]) if len(argv) > 2 and argv[0] == "--partition" else None
    command = argv[2:]
    if not spec or int(spec[1]) > int(spec[2]) or command[:3] != ["cargo", "nextest", "run"]:
        raise SystemExit("usage: shard_run.py --partition count:k/n cargo nextest run <flags> [-E <filterset>]")
    rest, picked = [], []
    words = iter(command)
    for word in words:
        if word == "-E":
            picked += ["-E", next(words)]
        else:
            rest.append(word)
    return int(spec[1]), int(spec[2]), rest, picked


def listing(command: list[str], filters: list[str]) -> tuple[list[deal.Test], set[str]]:
    """The tests `command` would run under `filters`, and the integration binaries."""
    flags = [w for w in command[3:] if w.split("=")[0] not in RUN_ONLY]
    out = subprocess.run(["cargo", "nextest", "list", *flags, "--message-format", "json", *filters],
                         check=True, stdout=subprocess.PIPE, text=True).stdout
    suites = json.loads(out)["rust-suites"]
    tests = [(binary, name) for binary, suite in suites.items()
             for name, case in suite.get("testcases", {}).items()
             if case["filter-match"]["status"] == "matches"]
    return sorted(tests), {binary for binary, suite in suites.items() if suite["kind"] == "test"}


def main(argv: list[str]) -> int:
    k, n, command, picked = parse(argv)
    tests, integration = listing(command, picked)
    if not tests and not picked:
        print("shard: the suite lists no test")
        return 1
    gpu = {t for t in tests if deal.is_gpu(t, integration)}
    table = times.load()
    shards = deal.deal(tests, n, table, gpu)
    mine = sorted(shards[k - 1])
    chosen = [word for f in deal.filtersets(mine) for word in ("-E", f)]
    wrong = deal.gaps(tests, shards)
    if mine and listing(command, chosen)[0] != mine:
        wrong.append("nextest reads this shard's names as other tests than the deal's")
    if wrong:
        print("shard: tests not in exactly one shard:\n  " + "\n  ".join(wrong[:20]))
        return 1
    timed = sum(table.get(t, 0.0) for t in mine)
    print(f"shard {k}/{n}: {len(mine)} of {len(tests)} tests, {len(gpu & set(mine))} of them GPU, "
          f"{timed:.0f} s of them timed", flush=True)
    empty_passes = [] if any(w.startswith("--no-tests") for w in command) else ["--no-tests=pass"]
    sys.stdout.flush()
    os.execvp(command[0], [*command, *empty_passes, *chosen])


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
