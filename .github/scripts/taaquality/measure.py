"""Scoring a view's frames against `ref`'s (the same frames at four times the pixels), and the crops to
look at. The measures are #2209's `measure.py`'s; a changed one makes old tables incomparable."""

from __future__ import annotations

import subprocess
from pathlib import Path

import numpy as np

from taaquality import Refused

DRIFT = [f"drift_{k:02d}" for k in range(9, 25)]
MOVE = [f"move_{k:02d}" for k in range(21, 41)]
SHEET = ("ref", "none", "taa", "taau_067", "taau_050", "bil_050")
UP = 4  # a crop's enlargement


def luma(a):
    return a @ np.array([0.299, 0.587, 0.114], np.float32)


def sharp(a) -> float:
    """The mean gradient: how much fine contrast the image holds."""
    l = luma(a)
    return float(np.abs(np.diff(l, axis=0)).mean() + np.abs(np.diff(l, axis=1)).mean())


def psnr(a, b) -> float:
    return float(10 * np.log10(255 ** 2 / max(((a - b) ** 2).mean(), 1e-9)))


class View:
    """One view's rendered frames under `out`, `w` by `h`, for `modes` (without `ref`)."""

    def __init__(self, out: Path, w: int, h: int, modes: list[str]):
        self.out, self.w, self.h, self.modes = out, w, h, modes
        self.flicks = {}

    def load(self, mode: str, name: str):
        path = self.out / mode / f"{name}.png"
        done = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
                              stdin=subprocess.DEVNULL, capture_output=True)
        if len(done.stdout) != self.w * self.h * 3:
            raise Refused(f"cannot read {path} as {self.w}x{self.h}: {done.stderr.decode(errors='replace').strip()}")
        return np.frombuffer(done.stdout, np.uint8).reshape(self.h, self.w, 3).astype(np.float32)

    def flicker(self, mode: str):
        """Each pixel's deviation over 8 more frames of the settled still view."""
        return np.stack([luma(self.load(mode, f"flick_{i}")) for i in range(1, 9)]).std(axis=0)

    def rows(self) -> dict[str, dict]:
        """Every mode's scores, by `taaquality.COLUMNS`' keys."""
        still = self.load("ref", "still")
        refs = {name: self.load("ref", name).astype(np.uint8) for name in DRIFT + MOVE}
        ref_sharp = {name: sharp(refs[name].astype(np.float32)) for name in refs}

        def moving(mode, names):
            scores = []
            for name in names:
                frame = self.load(mode, name)
                scores.append((psnr(frame, refs[name].astype(np.float32)), sharp(frame)))
            near, fine = np.mean(scores, axis=0)
            return float(near), float(fine / _some(np.mean([ref_sharp[n] for n in names])))

        found = {}
        for mode in self.modes:
            settled = self.load(mode, "still")
            self.flicks[mode] = self.flicker(mode)
            drift, move = moving(mode, DRIFT), moving(mode, MOVE)
            found[mode] = {
                "still_psnr": psnr(settled, still), "still_sharp": sharp(settled) / _some(sharp(still)),
                "first_psnr": psnr(self.load(mode, "first"), still),
                "flicker": float(np.percentile(self.flicks[mode], 99)),
                "drift_psnr": drift[0], "drift_sharp": drift[1], "move_psnr": move[0], "move_sharp": move[1],
            }
        return found

    def sheets(self) -> list[str]:
        """Write the crops, after [`rows`]; a line for each."""
        g = luma(self.load("ref", "still"))
        detail = np.zeros((self.h, self.w), np.float32)
        detail[:-1] += np.abs(np.diff(g, axis=0))
        detail[:, :-1] += np.abs(np.diff(g, axis=1))
        said = [self.sheet("look_1_most_detail_still", "still", detail)]
        if "taa" in self.modes:
            said.append(self.sheet("look_2_most_taa_flicker_still", "still", self.flicks["taa"]))
        if "taau_050" in self.modes:
            worst = np.abs(self.load("taau_050", "move_30") - self.load("ref", "move_30")).mean(-1)
            said.append(self.sheet("look_3_worst_upscaled_move", "move_30", worst))
        maps = [m for m in ("taa", "taau_050") if m in self.modes]
        if maps:
            grey = [np.clip(self.flicks[m] * 24, 0, 255)[..., None].repeat(3, -1) for m in maps]
            path = self.save(np.concatenate(grey, 1), "look_4_flicker_maps")
            said.append(f"wrote {path}  (white = flickers while still; left to right: {', '.join(maps)})")
        return said

    def sheet(self, name: str, frame: str, score) -> str:
        """Each mode's crop where `score` sums highest, enlarged, three a row."""
        cw, ch = self.w // 6, self.h // 5
        y, x = window(score, cw, ch)
        cols = [m for m in SHEET if m == "ref" or m in self.modes]
        tiles = [self.load(m, frame)[y:y + ch, x:x + cw].repeat(UP, 0).repeat(UP, 1) for m in cols]
        tiles = [np.pad(t, ((6, 6), (6, 6), (0, 0)), constant_values=255) for t in tiles]
        rows = [np.concatenate(tiles[i:i + 3], 1) for i in range(0, len(tiles), 3)]
        wide = rows[0].shape[1]
        rows = [np.pad(r, ((0, 0), (0, wide - r.shape[1]), (0, 0)), constant_values=255) for r in rows]
        path = self.save(np.concatenate(rows, 0), name)
        return f"wrote {path}  (crop at x={x} y={y}; order: {', '.join(cols)})"

    def save(self, image, name: str) -> Path:
        path = self.out / f"{name}.png"
        h, w, _ = image.shape
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w}x{h}",
                        "-i", "-", str(path)], input=np.clip(image, 0, 255).astype(np.uint8).tobytes(), check=True)
        return path


def _some(value: float) -> float:
    """A divisor that a view of one flat colour does not make zero."""
    return max(float(value), 1e-9)


def window(score, cw: int, ch: int) -> tuple[int, int]:
    """The top-left corner (y, x) of the `cw` by `ch` window where `score` sums highest."""
    c = np.cumsum(np.cumsum(np.pad(score, ((1, 0), (1, 0))), 0), 1)
    total = c[ch:, cw:] - c[:-ch, cw:] - c[ch:, :-cw] + c[:-ch, :-cw]
    y, x = np.unravel_index(np.argmax(total), total.shape)
    return int(y), int(x)
