"""Rendering a view's modes: one `play` process each, so every mode sees the same sim frames."""

from __future__ import annotations

import json
import re
import shutil
import subprocess
from pathlib import Path

from taaquality import MODES, Refused

SCENARIO = Path(__file__).with_name("scenario.lua")


def lua(out: Path, mode: str, view: str) -> str:
    """The scenario of one mode: its settings, then `scenario.lua`."""
    scale, taa, fxaa, quality, mip = MODES[mode]
    run = (f"local RUN = {{ out = {json.dumps(str(out), ensure_ascii=False)}, mode = \"{mode}\", view = {{ {view} }}, "
           f"scale = {scale}, taa = {str(taa).lower()}, fxaa = {str(fxaa).lower()}, "
           f"quality = \"{quality}\", mip = {mip} }}\n")
    return run + SCENARIO.read_text()


def render(play: str, project: Path, scene: str | None, res: str, view: str, mode: str, out: Path) -> None:
    """Draw `mode`'s frames into `out/<mode>/`, over none of an earlier run's."""
    frames = out / mode
    clear(out, [mode])
    shutil.rmtree(frames / "run", ignore_errors=True)  # or a run that dies early is explained by the last one's log
    frames.mkdir(parents=True, exist_ok=True)
    scenario = out / f"{mode}.lua"
    scenario.write_text(lua(frames, mode, view))
    cmd = [play, "--project", str(project), *(["--scene", scene] if scene else []), "--size", res]
    done = subprocess.run([*cmd, str(scenario), str(frames / "run")], text=True, capture_output=True)
    if done.returncode != 0:
        raise Refused(f"mode {mode} did not render: {failure(frames / 'run', done.stdout + done.stderr)}")
    if not (frames / "still.png").exists():
        raise Refused(f"mode {mode} drew no frame: this machine has no GPU adapter (nor a software one, lavapipe)")


def failure(run: Path, said: str) -> str:
    """Why `play` failed: the checks its `results.json` holds as failed and the scenario's Lua error, which
    only its console log holds; else the end of what it said."""
    try:
        results = json.loads((run / "results.json").read_text())
    except (OSError, ValueError):
        results = {}
    checks = [a.get("message", "") for a in results.get("expectations", []) if not a.get("passed", True)]
    return "; ".join([*checks, *lua_error(run)]) or "\n".join(said.strip().splitlines()[-8:])


def lua_error(run: Path) -> list[str]:
    """The error that ended the scenario, without its traceback; empty when none did."""
    try:
        log = (run / "console.log").read_text(errors="replace")
    except OSError:
        return []
    found = re.search(r"^\[ERROR\] \[Scenario error\] (.+?)(?=\nstack traceback:|\n\[(?:INFO|WARN|ERROR)\] |\Z)", log, re.M | re.S)
    return [found[1].strip()] if found else []


def clear(out: Path, modes: list[str]) -> None:
    """Delete the frames `render` drew (about 1.5 GB a view at 1080p); each mode's run log stays."""
    for mode in modes:
        for frame in (out / mode).glob("*.png"):
            frame.unlink()


def generate(game: str, into: Path) -> None:
    """Build the test game's project into `into`."""
    done = subprocess.run([game, "taa", "--out", str(into)], text=True, capture_output=True)
    if done.returncode != 0:
        shown = "\n".join((done.stdout + done.stderr).strip().splitlines()[-8:])
        raise Refused(f"the test game did not generate:\n{shown}")


def binaries(given: str | None) -> tuple[str, str]:
    """`play` and `game`: the ones in the folder `given`, else this checkout's, built for release."""
    if given:
        folder = Path(given).resolve()
    else:
        build = ["cargo", "build", "--release", "--quiet", "--locked", "--features", "dev"]
        if subprocess.run([*build, "--bin", "play", "--bin", "game"]).returncode != 0:
            raise Refused("the build failed")
        meta = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"], text=True, capture_output=True)
        folder = Path(json.loads(meta.stdout)["target_directory"]) / "release"
    found = [shutil.which(str(folder / name)) for name in ("play", "game")]
    if None in found:
        raise Refused(f"no play and game binaries in {folder}")
    return found[0], found[1]
