"""Which model a coder runs on, cloud or local, and why (#1726, #2490, #2630, #2824, #2891).

The operator's rule (#2824): **Sonnet by default, Opus where the risk is named,
Haiku where the code already shows how** (#2891), and tighten where it fails
(`make model-report`).
Sonnet's briefed issues came back 0.76 review rounds each against 1.17 for the
rest, at half of Opus's price per token; this is not banking software, and a
little more breakage, fixed by the review loop, is worth the price. [`choose`]
applies it, first match wins:

1. **A `Model:` line** ([`model_lines`], the operator's decision for one issue,
   #2490): a whole line `Model: <word>` outside a fenced block, the word one of
   [`MODELS`]. Any other word, or two lines, is refused: a guess would launch
   the wrong coder.
2. **A model label** ([`labelled`]), set by whoever writes or briefs the issue:
   `haiku`, `sonnet` or `opus`. Two on one issue are refused, naming both.
   `haiku` is how Haiku gets its work (#2891): the operator prices Haiku 5.5 a
   little under Sonnet 5.5, the gap wider than Sonnet's to Opus, so it takes what
   follows something already on `main` with its tests named and nothing to
   design, find out or measure (`issue-batch`, *Model labels*, has the test).
   That is a judgement of the issue, not of its paths, so it is a label and no
   rule here; read before rule 3, it says a change on a risky path is mechanical.
3. **Opus, by risk read from the issue and the brief it launches on** ([`risk`], #2850): the `architecture` label
   (the work is mostly design choices); a path the body names under
   `dispatch/sensitive.py`'s table or a `//! stored-format:` marker, the very
   paths `make review-level` asks the reviewer to read hardest; a path whose
   directory `main` does not have, which is a new module, whose groundwork is
   Opus's ([`new_directory`]). Issues name code by path (CLAUDE.md), which is
   what makes this readable from the body; a brief's required `Touches:` line names the paths
   its coder edits, so it counts too (the reason says `touches`), and no other line of the brief does. Only a path whose first segment is a
   top-level directory of `main` is read, so a path relative to a module
   (`dispatch/model.py`) or a URL is never taken for a new one.
4. **Haiku** for an issue whose only kind label ([`KINDS`]) is `documentation`,
   forced to a coder (`make coder ARGS=--force`).
5. **Everything else: Sonnet.**

A coder keeps its model for every round: the review loop is capped at three
reviews instead (`stage.REVIEWS`), never answered with a bigger model.

**A local coder is picked the same way** (#2891): `make coder ARGS=--local`
(`launch.local`) answers the `Agent` tool's `subagent_type` pinned to the model
([`CODERS`]). It was pinned to Opus before, for no reason but that nothing asked
[`choose`]: a branch is local because it needs the machine, which says nothing
about how hard its code is.

**What is refused, never clamped** ([`launchable`]): only the ids in [`MODELS`]
launch, at an effort in [`EFFORTS`]. Fable, `xhigh` and `max` exit with an error
naming what was asked (a `Model: fable` line, a routine body, a future default),
so a rule someone skipped is seen. A routine names no effort: the cloud session reads
its model's effort from `.claude/settings.json`'s `modelSettings` ([`effort_of`] reads
the same entry for the `Launch:` line), so there is one source and the API's dropped
`effort` field is never relied on.

**Documentation-only is not dispatched** ([`stop`]): an issue whose only kind
label is `documentation`, with no `Model:` line and no model label, is the
orchestrator's to write, refused unless forced.

[`choose`] answers the model and the reason, which `make coder` prints (its dry
run too); a real launch records it on the issue as [`launch_line`], the machine
line `make model-report` reads back ([`parse_launch`]).
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

from dispatch import sensitive
from merging.watch import board
from merging.watch.order import PRIORITY

#: The ids a coder may run on. A new generation changes these lines, nothing else.
MODEL = "claude-opus-5-6"
SONNET = "claude-sonnet-5-6"
HAIKU = "claude-haiku-5-5"

#: What a `Model:` line or a model label may name, and the id it launches.
MODELS = {"haiku": HAIKU, "opus": MODEL, "sonnet": SONNET}

#: The local `coder` definition (`.claude/agents/`) that runs on each model (#2891).
CODERS = {MODEL: "coder", SONNET: "coder-sonnet", HAIKU: "coder-haiku"}

#: The `reviewer` definition (`.claude/agents/`): every review runs on Opus (`MODEL`), whatever model wrote the code.
REVIEWER = "reviewer"

#: What is refused by name: dearer than the rule allows (#2824).
REFUSED = ("fable",)

EFFORT = "medium"
EFFORTS = ("low", "medium", "high")

ARCHITECTURE = "architecture"

#: The kind labels of CLAUDE.md's table; an issue whose only one is `documentation` is the
#: orchestrator's to write.
DOCUMENTATION = "documentation"
KINDS = (DOCUMENTATION, *PRIORITY)

#: A line of its own in the issue body, `Model: <name>`, ignoring case and spaces.
MODEL_LINE = re.compile(r"[ \t]*Model:[ \t]*(\S*)[ \t]*", re.IGNORECASE)
FENCE = re.compile(r"[ \t]*(```|~~~)")

#: A repository path in prose: segments joined by `/`, not inside a URL or a longer word.
TOUCHES = re.compile(r"^[ \t>*_-]*Touches[*_]*[ \t]*:[*_ \t]*(\S.*)$", re.IGNORECASE | re.MULTILINE)
PATH = re.compile(r"(?<![\w./:-])((?:\.github|[A-Za-z_][\w-]*)(?:/[\w.-]+)+/?)")

#: The record a launch posts on its issue (#2824): `Launch: <model id> at <effort> (<reason>)`;
#: a record without the effort (written before it was named) reads back too.
LAUNCH = re.compile(r"Launch: (\S+)(?: at \w+)? \((.*)\)")

ROOT = Path(__file__).resolve().parents[3]

#: The settings file whose `modelSettings` holds each model's effort (Opus at `low`, the rest at
#: `medium`); its top-level `effortLevel` is the fallback for a model with no entry.
SETTINGS = ROOT / ".claude" / "settings.json"


@dataclass(frozen=True)
class Choice:
    model: str
    why: str


@dataclass(frozen=True)
class Tree:
    """What rule 3 reads of `main`: its directories and its `stored-format` markers."""
    dirs: frozenset[str]
    markers: dict[str, str]


def main_tree(rev: str = "origin/main", cwd: Path = ROOT) -> Tree:
    """`rev`'s directories (`HEAD`'s when `rev` cannot be read, said on stderr) and markers.
    Neither readable leaves no directory, so no path is read as new."""
    for tree in (rev, "HEAD"):
        done = subprocess.run(["git", "ls-tree", "-r", "-d", "--name-only", tree], capture_output=True,
                              text=True, check=False, cwd=cwd)
        if done.returncode == 0:
            break
        print(f"coder: cannot read {tree}'s directories", file=sys.stderr)
    dirs = frozenset(done.stdout.splitlines()) if done.returncode == 0 else frozenset()
    return Tree(dirs, sensitive.tree_markers(rev, cwd))


def model_lines(issue_body: str) -> list[str]:
    """The word of each whole `Model: <word>` line outside a fenced block; a line
    with more after the word is prose, not the line."""
    asked, fenced = [], False
    for line in issue_body.splitlines():
        if FENCE.match(line):
            fenced = not fenced
        elif not fenced and (found := MODEL_LINE.fullmatch(line)):
            asked.append(found.group(1))
    return asked


def asked(issue: dict) -> str | None:
    """The model the issue's `Model:` line names, or `None` without one.

    Raises `ValueError` naming what was asked and the accepted values for a line
    that names no model in [`MODELS`], or for two lines."""
    lines = model_lines(issue.get("body") or "")
    if not lines:
        return None
    accepted = ", ".join(sorted(MODELS))
    if len(lines) > 1:
        raise ValueError(f"the issue has {len(lines)} `Model:` lines; keep one, naming one of {accepted}")
    name = lines[0].strip().lower()
    if name in REFUSED:
        raise ValueError(f"the issue's `Model: {lines[0].strip()}` is refused: a coder runs on one of {accepted}")
    if name not in MODELS:
        raise ValueError(f"the issue's `Model: {lines[0].strip()}` names no model; write one of {accepted}, "
                         "or drop the line for the picker's choice")
    return name


def labelled(issue: dict) -> str | None:
    """The model label on the issue, or `None`; `ValueError` naming both when two are on it."""
    found = sorted(set(MODELS) & board.names(issue.get("labels")))
    if len(found) > 1:
        raise ValueError(f"the issue carries {len(found)} model labels, {', '.join(f'`{n}`' for n in found)}; "
                         "keep one")
    return found[0] if found else None


def named_paths(body: str) -> list[str]:
    """Every repository path the body names, in order, once each; a sentence's full stop after
    it (`crates/core/src/random.rs.`) is not part of it."""
    return list(dict.fromkeys(found.group(1).rstrip(".") for found in PATH.finditer(body)))


def new_directory(path: str, dirs: frozenset[str]) -> str | None:
    """The directory `path` names or sits in when `main` (`dirs`) lacks it, else `None`. A path
    ending in `/`, or whose last segment has no `.`, is a directory; any other is a file in one.
    A path whose first segment is no top-level directory of `main` is not read."""
    if path.split("/", 1)[0] not in dirs:
        return None
    last = path.rstrip("/").rsplit("/", 1)
    folder = path.rstrip("/") if path.endswith("/") or "." not in last[-1] else last[0]
    return None if folder in dirs else folder


def touches(brief: str) -> str | None:
    """The text of the brief's `Touches:` line (the paths its coder edits), or `None` without one."""
    found = TOUCHES.search(brief or "")
    return found.group(1) if found else None


def own_paths(brief: str) -> list[str]:
    """The paths on the brief's `Touches:` line: the rest of a brief names other coders' files
    (`Siblings in flight:`) or context (`Builds on:`), which are not this coder's to touch."""
    return named_paths(touches(brief) or "")


def risk(issue: dict, tree: Callable[[], Tree], brief: str = "") -> str | None:
    """Why the issue is Opus's by rule 3, or `None`; the issue body is read first, then the `brief`
    the launch runs on. `tree` is read only when either names a path."""
    if ARCHITECTURE in board.names(issue.get("labels")):
        return f"labelled `{ARCHITECTURE}`"
    paths = [(path, "") for path in named_paths(issue.get("body") or "")]
    paths += [(path, " touched") for path in own_paths(brief) if path not in dict(paths)]
    read = tree() if paths else None
    for path, where in paths:
        if reasons := sensitive.reasons_for(path, read.markers):
            return f"{'touches' if where else 'names'} `{path}`, under {reasons[0]}"
    for path, where in paths:
        if folder := new_directory(path, read.dirs):
            return f"{'touches' if where else 'names'} `{path}`, whose directory `{folder}/` main does not have"
    return None


def documentation_only(issue: dict) -> bool:
    return set(KINDS) & board.names(issue.get("labels")) == {DOCUMENTATION}


def choose(issue: dict, *, force: bool = False, tree: Callable[[], Tree] = main_tree, brief: str = "") -> Choice:
    """The model #`issue`'s coder runs on and why, by the module's five rules; `force` is
    `make coder ARGS=--force`; `brief` is the text of the `Brief` comment the launch runs on, read by rule 3 too. Raises `ValueError` for a refused `Model:` line or two model labels."""
    if (name := asked(issue)) is not None:
        return Choice(MODELS[name], f"the issue's `Model: {name}` line")
    if (name := labelled(issue)) is not None:
        return Choice(MODELS[name], f"labelled `{name}`")
    if why := risk(issue, tree, brief):
        return Choice(MODEL, why)
    if force and documentation_only(issue):
        return Choice(HAIKU, f"labelled `{DOCUMENTATION}` alone and forced to a coder")
    return Choice(SONNET, "the default")


def launchable(context: dict) -> None:
    """Refuse (`ValueError`, naming what was asked) a routine's `session_context` whose model is
    not one of [`MODELS`] or whose effort, when it names one, is past `high`."""
    ids = ", ".join(sorted(MODELS.values()))
    if (asked_model := context.get("model")) not in MODELS.values():
        raise ValueError(f"a coder runs on one of {ids}, never {asked_model!r}")
    if (effort := context.get("effort", EFFORT)) not in EFFORTS:
        raise ValueError(f"a launch runs at an effort from {EFFORTS[0]} to {EFFORTS[-1]}, never {effort!r}")


def effort_of(model_id: str) -> str:
    """The effort `model_id`'s sessions run at: its `modelSettings` entry in [`SETTINGS`], else the
    file's top-level `effortLevel`, else [`EFFORT`]."""
    settings = json.loads(SETTINGS.read_text(encoding="utf-8"))
    entry = (settings.get("modelSettings") or {}).get(model_id) or {}
    return entry.get("effortLevel") or settings.get("effortLevel") or EFFORT


def launch_line(picked: Choice) -> str:
    """The first line of the comment a launch posts: `Launch: <model id> at <effort> (<reason>)`."""
    return f"Launch: {picked.model} at {effort_of(picked.model)} ({picked.why})"


def parse_launch(line: str) -> Choice | None:
    """A [`launch_line`] read back (the reason may hold parentheses), else `None`."""
    found = LAUNCH.fullmatch(line.strip())
    return Choice(found.group(1), found.group(2)) if found else None


def stop(issue: dict) -> str | None:
    """Why #`issue` is not dispatched (documentation-only, no `Model:` line or model label), or `None`."""
    if not documentation_only(issue) or model_lines(issue.get("body") or ""):
        return None
    if set(MODELS) & board.names(issue.get("labels")):
        return None
    return (f"its only kind label is `{DOCUMENTATION}`: the orchestrator writes it (CLAUDE.md, the orchestrator "
            "writes a doc PR itself); --force launches a Haiku coder unless the body names a risk, a model label "
            "or `Model:` line another")
