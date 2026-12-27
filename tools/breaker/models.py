#!/usr/bin/env python3
"""Remakes the committed breakable models: `python3 tools/breaker/models.py`."""

import importlib
import sys
from pathlib import Path

breaker = importlib.import_module("break")

ROOT = Path(__file__).resolve().parents[2]
FOLDER = ROOT / "games/topple/assets/models"
MODELS = {
    "vase.glb": "cylinder --name Vase --radius 0.15 --height 0.45 --sides 12 --pieces 10 "
    "--seed 4 --color 0.12 0.3 0.55",
    "crate.glb": "box --name Crate --size 0.6 0.6 0.6 --pieces 10 --seed 7 --color 0.45 0.27 0.11",
}


def make(folder):
    for file, args in MODELS.items():
        if breaker.main(args.split() + ["-o", str(Path(folder) / file)]):
            return 1
    return 0


if __name__ == "__main__":
    FOLDER.mkdir(parents=True, exist_ok=True)
    sys.exit(make(FOLDER))
