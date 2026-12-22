"""`make taa-quality`: every anti-aliasing mode of one still view, scored against the same frames at
render scale 2 (#2971, the kit #2209 decided TAA's quality with, its method kept so tables compare).

This module holds the modes, the arguments and the tables, stdlib only; `render.py` runs `play`,
`measure.py` reads the frames (numpy and ffmpeg, the one third-party import under `.github/scripts/`,
made only once a run has found it present: [`missing`]).
"""

from __future__ import annotations

import importlib.util
import re
import shutil

# mode: render scale, TAA, FXAA, TAA quality, mip bias. Every run renders `ref`.
MODES = {
    "ref": (2.0, False, False, "High", 0),
    "none": (1.0, False, False, "High", 0),
    "fxaa": (1.0, False, True, "High", 0),
    "taa": (1.0, True, False, "High", 0),
    "taa_vh": (1.0, True, False, "VeryHigh", 0),
    "taa_mip": (1.0, True, False, "High", -1),
    "taau_067": (0.67, True, False, "High", 0),
    "taau_050": (0.5, True, False, "High", 0),
    "bil_067": (0.67, False, True, "High", 0),
    "bil_050": (0.5, False, True, "High", 0),
}
# The test game's views: the entities `games/taa/recipe.lua` names so.
VIEWS = ("leaves", "water", "glasses", "bars", "strip")

# A row's columns: key, heading, decimals. `docs/testing.md` says what each means.
COLUMNS = (
    ("still_psnr", "still psnr", 1),
    ("still_sharp", "sharp", 2),
    ("first_psnr", "first-frame psnr", 1),
    ("flicker", "flicker", 2),
    ("drift_psnr", "drift psnr", 1),
    ("drift_sharp", "sharp", 2),
    ("move_psnr", "move psnr", 1),
    ("move_sharp", "sharp", 2),
)


class Refused(Exception):
    """A run that cannot start or go on; its message says what to do."""


def modes(text: str) -> list[str]:
    """`MODES=a,b` in table order, `ref` left out (it always renders); every mode when empty."""
    asked = [m for m in text.split(",") if m]
    unknown = [m for m in asked if m not in MODES]
    if unknown:
        raise Refused(f"unknown mode {', '.join(unknown)}; the modes: {', '.join(MODES)}")
    picked = [m for m in MODES if m != "ref" and (not asked or m in asked)]
    if not picked:
        raise Refused("MODES names only ref, which every mode is scored against: name one more")
    return picked


def views(text: str, own_game: bool) -> list[tuple[str, str]]:
    """`VIEW` as (folder name, Lua table body): a pose of five numbers, or entity names, one view each.
    Empty is every view of the test game, or a project's main camera as authored."""
    parts = [p.strip() for p in text.split(",") if p.strip()]
    if not parts:
        return [(v, f'"{v}"') for v in VIEWS] if own_game else [("camera", "")]
    numbers = [p for p in parts if re.fullmatch(r"[-+]?(\d+\.?\d*|\.\d+)([eE][-+]?\d+)?", p)]
    if len(numbers) == len(parts) == 5:
        return [("pose", ", ".join(parts))]
    bad = [p for p in parts if not re.fullmatch(r"[A-Za-z_][\w -]*", p)]
    if numbers or bad:
        raise Refused(f"VIEW={text}: give x,y,z,yaw,pitch (five numbers), or names of entities whose pose to take")
    unknown = [p for p in parts if own_game and p not in VIEWS]
    if unknown:
        raise Refused(f"the test game has no view {', '.join(unknown)}; its views: {', '.join(VIEWS)}")
    return [(p, f'"{p}"') for p in dict.fromkeys(parts)]


def size(text: str) -> tuple[int, int]:
    """`RES=WxH`; the reference draws twice each side, and a crop needs a few pixels."""
    found = re.fullmatch(r"(\d+)x(\d+)", text)
    w, h = (int(found[1]), int(found[2])) if found else (0, 0)
    if not (32 <= w <= 4096 and 32 <= h <= 4096):
        raise Refused(f"RES={text}: give WxH, each side 32 to 4096")
    return w, h


def missing() -> list[str]:
    """What this machine lacks to measure, each with how to get it."""
    tools = [] if shutil.which("ffmpeg") else ["ffmpeg (sudo apt-get install ffmpeg)"]
    return tools + ([] if importlib.util.find_spec("numpy") else ["numpy (sudo apt-get install python3-numpy)"])


def table(rows: dict[str, dict]) -> str:
    """A view's rows, one a mode."""
    return _lines(rows, lambda value, digits: f"{value:.{digits}f}")


def change(rows: dict[str, dict], before: dict[str, dict]) -> str:
    """Each mode's row minus the earlier run's; a mode only one of them has is named, not compared."""
    both = {m: {k: r[k] - before[m][k] for k, _, _ in COLUMNS} for m, r in rows.items() if m in before}
    lone = [m for m in MODES if (m in rows) != (m in before)]
    said = _lines(both, _signed) if both else "no mode in common"
    return said + (f"\nnot compared (in one run only): {', '.join(lone)}" if lone else "")


def _signed(value: float, digits: int) -> str:
    text = f"{value:+.{digits}f}"
    return text if float(text) else f"{0:.{digits}f}"  # never "-0.0"


def _lines(rows: dict[str, dict], show) -> str:
    head = f"{'mode':9} | " + " | ".join(h for _, h, _ in COLUMNS)
    body = (f"{m:9} | " + " | ".join(f"{show(r[k], d):>{len(h)}}" for k, h, d in COLUMNS) for m, r in rows.items())
    return "\n".join([head, *body])
