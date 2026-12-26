"""A fake machine for `bench-ab --prs` (#3132): `test_stress_flow.Fake` with a head per
pull request, legs that write reports, and failures or conflicts by name."""

from __future__ import annotations

import json
import subprocess
import tempfile
from pathlib import Path

from tests.bench.test_stress_flow import Fake, bench_ab

# What each head's build "measures"; `main` reads 4.
AVG = {"1": 1.0, "2": 2.0, "3": 3.0, "4": 3.5}


class Several(Fake):
    def __init__(self, fail=(), conflicts=()):
        super().__init__()
        self.fail, self.conflicts, self.legs = set(fail), set(conflicts), []

    def take(self, root, name, sha, pid, locked, exclusive=False):
        tree = super().take(root, name, sha, pid, locked, exclusive)
        tree.mkdir(parents=True, exist_ok=True)
        return tree

    def merge(self, tree, pr, sha):
        if pr in self.conflicts:
            raise RuntimeError(f"PR #{pr} does not merge cleanly with main")
        return "x" * 40

    def run(self, argv, **_):
        if argv[0] == "ps":
            return subprocess.CompletedProcess(argv, 0, "", "")
        binary = next(a for a in argv if a.endswith(("bench-scenes", "play")))
        pr = next((n for n in AVG if f"pr-{n}-head" in binary), None)
        out = Path(argv[-1])
        yard = out.parent.name == "stress"
        leg = out.parent.parent.name if yard else out.name
        if yard:
            leg = f"stress {leg}"
        if leg.endswith("pr") and pr:
            leg = leg[:-2] + f"pr-{pr}"
        if leg not in self.legs:
            self.legs.append(leg)
        avg = AVG.get(pr, 4.0)
        out.mkdir(parents=True, exist_ok=True)
        if yard:
            (out / "bench.json").write_text(json.dumps({"metrics": [["cpu_ms", {"avg": avg}]]}))
        else:
            report = out / "yard-0123abcd" / "a.json"
            report.parent.mkdir(parents=True, exist_ok=True)
            report.write_text(json.dumps({"rows": [{"metric": "cpu_ms", "avg": avg}]}))
        return subprocess.CompletedProcess(argv, 1 if leg in self.fail else 0, "", "")

    def go(self, prs: str, *argv, over=None) -> tuple[int, str]:
        over = {"trees.fetch_all": lambda wanted, again: ("m" * 40, {n: "p" * 40 for n in wanted}, {}),
                "trees.merge_main": self.merge, **(over or {})}
        project = str(Path(tempfile.mkdtemp()))
        return self.main("--project", project, *argv, over=over, asked=("--prs", prs))

    def table(self, pr: int) -> Path:
        return self.root / "out" / "bench" / "ab" / f"pr-{pr}" / "table.md"

    def row(self, pr: int) -> str:
        return next(line for line in self.table(pr).read_text().splitlines() if line.startswith("| cpu_ms"))
