#!/usr/bin/env python3
"""Delete the shader caches a newer run of `main` replaced (#3414).

    shader_cache.py --run <run id> [--ref refs/heads/main]

An Actions cache cannot be overwritten, so each whole run of `main` saves its set under
its own run id (`.github/actions/shader-cache`) and this drops the older ones, which would
otherwise count against the repository's quota until GitHub evicts them. A run that saved
nothing deletes nothing, and one a newer run overtook never touches the newer one's.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys

import ghrest

PREFIX = "mesa-shaders-"


def run_of(key: str) -> int | None:
    """The run that saved `key`, its last field; `None` for a key of another shape."""
    last = key.rsplit("-", 1)[-1]
    return int(last) if key.startswith(PREFIX) and last.isdigit() else None


def replaced(caches: list[dict], run: int) -> list[dict]:
    """The caches saved by runs before `run`, when `run` itself saved one."""
    runs = [(run_of(cache["key"]), cache) for cache in caches]
    if not any(saved == run for saved, _ in runs):
        return []
    return [cache for saved, cache in runs if saved is not None and saved < run]


def gh(*args: str) -> str:
    return subprocess.run(["gh", "api", *args], check=True, capture_output=True, text=True).stdout


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--run", type=int, required=True)
    parser.add_argument("--ref", default="refs/heads/main")
    args = parser.parse_args(argv)
    at = f"repos/{ghrest.slug()}/actions/caches"
    caches = json.loads(gh(f"{at}?key={PREFIX}&ref={args.ref}&per_page=100"))["actions_caches"]
    for cache in caches:
        print(f"{cache['size_in_bytes'] / 1e6:.1f} MB {cache['key']}")
    for cache in replaced(caches, args.run):
        gh("--method", "DELETE", f"{at}/{cache['id']}")
        print(f"deleted {cache['key']}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
