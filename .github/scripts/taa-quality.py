#!/usr/bin/env python3
"""`taa-quality.py --out DIR [--project DIR] …`: TAA's quality as a table and a sheet of crops, per view.

`make taa-quality` is this; `docs/testing.md`, *TAA's quality*, says what the columns mean. Each view
lands in `OUT/<view>/`: `table.txt`, `scores.json` (what a later `--before` reads) and the `look_*.png`
crops. A signal, never a gate. Exits 0 with its tables, 2 when it cannot run, 3 when numpy or ffmpeg
is missing.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import taaquality
from taaquality import Refused, render


def earlier(before: Path | None, view: str, res: str) -> dict | None:
    """The kept scores of `view` in an earlier run's folder; refused when they are of another size."""
    if before is None:
        return None
    path = before / view / "scores.json"
    try:
        kept = json.loads(path.read_text())
        kept_res, rows = kept["res"], kept["modes"]
    except (OSError, ValueError, KeyError, TypeError) as e:
        raise Refused(f"BEFORE has no scores of the view {view} ({path}: {e})") from e
    if kept_res != res:
        raise Refused(f"BEFORE's {view} was measured at {kept_res}, this run is at {res}: scores only compare at one size")
    return rows


def one_view(a, play: str, project: Path, name: str, view: str, modes: list[str], before: dict | None) -> None:
    from taaquality.measure import View

    out = a.out / name
    out.mkdir(parents=True, exist_ok=True)
    for mode in ["ref", *modes]:
        print(f"== {name}: {mode}", flush=True)
        render.render(play, project, a.scene, a.res, view, mode, out)
    frames = View(out, *taaquality.size(a.res), modes)
    rows = frames.rows()
    said = [f"{name}, {a.res}", taaquality.table(rows)]
    if before is not None:
        said += [f"change against {a.before}", taaquality.change(rows, before)]
    said += frames.sheets()
    (out / "table.txt").write_text("\n".join(said) + "\n")
    (out / "scores.json").write_text(json.dumps({"res": a.res, "modes": rows}, indent=1) + "\n")
    print("\n" + "\n".join(said) + "\n", flush=True)
    if not a.keep:
        render.clear(out, ["ref", *modes])


def run(a) -> None:
    taaquality.size(a.res)
    modes, views = taaquality.modes(a.modes), taaquality.views(a.view, a.project is None)
    if a.scene and a.project is None:
        raise Refused("SCENE names a project's scene: give PROJECT too")
    if a.before and a.before.resolve() == a.out.resolve():
        raise Refused("BEFORE and OUT are one folder: this run would overwrite what it compares with")
    kept = {name: earlier(a.before, name, a.res) for name, _ in views}
    a.out = a.out.resolve()
    play, game = render.binaries(a.bin_dir)
    project = a.project
    if project is None:
        project = a.out / "project"
        render.generate(game, project)
    for name, view in views:
        one_view(a, play, project.resolve(), name, view, modes, kept[name])


def main(argv=None) -> int:
    p = argparse.ArgumentParser(prog="taa-quality.py")
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--project", type=Path, help="a game project (default: the test game games/taa)")
    p.add_argument("--scene", help="a scene of the project (default: the one it starts in)")
    p.add_argument("--view", default="", help="x,y,z,yaw,pitch or entity names")
    p.add_argument("--res", default="1920x1080")
    p.add_argument("--modes", default="", help="a,b (default: every mode)")
    p.add_argument("--before", type=Path, help="an earlier run's --out, to print the change against")
    p.add_argument("--keep", action="store_true", help="keep the raw frames")
    p.add_argument("--bin-dir", help="take play and game from this folder instead of building them")
    a = p.parse_args(argv)
    lacking = taaquality.missing()
    if lacking:
        print(f"taa-quality: missing {' and '.join(lacking)}", file=sys.stderr)
        return 3
    try:
        run(a)
    except Refused as e:
        print(f"taa-quality: {e}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
