"""The legs of `make bench-ab` (#2381): `main`, the PR's head, `main` again, or several
heads between shared `main` legs (`order`, #3132).

Each leg is one `bench-scenes` run of its tree's build, into a folder of its
own under `out/bench/ab/pr-<n>/` (emptied first, so no leg compares with an
older run). The PR's leg and the second `main` leg both run with `--before` the
first `main` leg's folder, so each prints its change against the same numbers;
`table` reads the three folders. Legs run back to back and never interleave
scene by scene: interleaving halves the drift but doubles the scene loads, and
three legs is what #2298 measured with.

Each leg runs in a memory-capped scope of its own where the machine gives one
(`systemd-run --user --scope -p MemoryMax=…`, Linux), the cap a fraction
([`CAP_FRACTION`]) of the memory available when the run starts, read then, never
written down: a leg that runs away is stopped instead of swapping the next
leg's timings. Where there is none (no user session) the legs run plain
and the run says so.

Each leg also starts with a shader cache of its own, empty, removed when the leg
ends (`cache_env`): a shared cache at its size cap would compile one leg's
pipelines on every load and cache the other's, so a leg's first load would
measure the cache, not the change.
"""

from __future__ import annotations

import shutil
import tempfile
from dataclasses import dataclass
from pathlib import Path

from bench import order

CAP_FRACTION = 0.75


class Stopped(RuntimeError):
    """A refusal before a leg (or a yard run) stopped the run; `done` is what had run by then,
    `(leg, code)` per leg finished, so its table can still be written (#2463)."""

    def __init__(self, said: str, done: list):
        super().__init__(said)
        self.done = done


@dataclass(frozen=True)
class Leg:
    name: str
    binary: Path
    out: Path
    before: Path | None


def plan(main_bin: Path, pr_bin: Path, root: Path) -> list[Leg]:
    """One pull request's three legs, in order, their reports under `root`."""
    return chain(main_bin, [[("pr", pr_bin, root / "pr")]], root)


def chain(main_bin: Path, grouped: list[list[tuple]], mains: Path) -> list[Leg]:
    """The legs in `order.sequence`: `grouped` holds each head's `(name, binary, out)`, the
    `main` legs' reports go under `mains`. Each leg prints its change against the `main`
    leg before it."""
    out, before = [], None
    for name, head in order.sequence(grouped):
        if name is None:
            out.append(Leg(head[0], head[1], head[2], before))
        else:
            out.append(Leg(name, main_bin, mains / name, before))
            before = mains / name
    return out


@dataclass(frozen=True)
class Ask:
    """What every leg is asked for, passed through to `bench-scenes`."""
    project: Path
    scenes: str | None = None
    runs: int | None = None
    size: str | None = None
    sets: tuple[str, ...] = ()
    load_runs: int | None = None
    # `--no-editor`: skip each scene's editor round (`EDITOR=0`), a third of
    # the legs' scene children
    no_editor: bool = False


def command(leg: Leg, ask: Ask) -> list[str]:
    """`bench-scenes`' command line for `leg`."""
    argv = [str(leg.binary), "--project", str(ask.project)]
    if ask.scenes:
        argv += ["--scenes", ask.scenes]
    if ask.runs:
        argv += ["--runs", str(ask.runs)]
    if ask.load_runs:  # only when asked: a `main` from before `--load-runs` has no such flag
        argv += ["--load-runs", str(ask.load_runs)]
    if ask.size:
        argv += ["--size", ask.size]
    for pair in ask.sets:
        argv += ["--set", pair]
    if ask.no_editor:  # only when asked: a `main` from before the editor round has no such flag
        argv += ["--no-editor"]
    if leg.before is not None:
        argv += ["--before", str(leg.before)]
    return argv + [str(leg.out)]


def cache_env(cache: Path) -> list[str]:
    """`env` assignments pointing the NVIDIA and Mesa shader caches at `cache`."""
    return [f"__GL_SHADER_DISK_CACHE_PATH={cache}", f"MESA_SHADER_CACHE_DIR={cache}"]


def available_bytes(meminfo: str) -> int | None:
    """`MemAvailable` from `/proc/meminfo`'s text, in bytes."""
    for line in meminfo.splitlines():
        if line.startswith("MemAvailable:"):
            return int(line.split()[1]) * 1024
    return None


def scope(cap: int | None, has_systemd: bool) -> tuple[list[str], str]:
    """The prefix a leg runs under, and the line that says what it is."""
    if cap is None or not has_systemd:
        return [], "legs run plain: no memory-capped scope on this machine (systemd-run --user)"
    prefix = ["systemd-run", "--user", "--scope", "--quiet", "-p", f"MemoryMax={cap}", "--"]
    gib = cap / 1024**3
    return prefix, f"each leg in its own scope capped at {gib:.1f} GiB ({CAP_FRACTION:.0%} of the memory available now)"


def unwatched(what: str, before, go) -> tuple[str | None, int | None]:
    """A timing with no watch on it: `before()`'s refusal, else `go()`'s code (`alone.Alone`'s shape)."""
    said = before()
    return (said, None) if said else (None, go())


def until_a_failure(leg, done) -> bool:
    return all(code == 0 for _, code in done)


def run(legs: list[Leg], ask: Ask, prefix: list[str], runner, before_each=None,
        alone=unwatched, needed=until_a_failure, after=None) -> list[tuple[Leg, int]]:
    """Run each leg in order through `runner(argv) -> exit code`. `needed(leg, done)` skips a
    leg no table can use (by default every leg after a failed one); `after(leg)` is told of
    each leg run.

    Each leg gets an empty shader cache of its own, made beside its report folder
    (same disk, not `/tmp`) and removed when the leg ends, however it ends.
    `before_each(leg)` returns a refusal to stop on (a build started mid-run), or `None`:
    [`Stopped`] is raised with the legs run so far. `alone` times each leg
    (`alone.Alone`), and may run it twice, each time with a fresh folder and cache.
    """
    done = []
    for leg in legs:
        if not needed(leg, done):
            continue
        leg.out.parent.mkdir(parents=True, exist_ok=True)

        def once(leg=leg):
            cache = Path(tempfile.mkdtemp(prefix=".shader-cache-", dir=leg.out.parent))
            try:
                if leg.out.exists():
                    shutil.rmtree(leg.out)
                return runner(prefix + ["env", *cache_env(cache)] + command(leg, ask))
            finally:
                shutil.rmtree(cache, ignore_errors=True)

        said, code = alone(f"the {leg.name} leg", lambda: before_each(leg) if before_each else None, once)
        if said:
            raise Stopped(f"before the {leg.name} leg: {said}", done)
        done.append((leg, code))
        if after:
            after(leg)
    return done
