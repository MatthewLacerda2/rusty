"""The states and events the merge state table crosses, and one run of the tooling over a combination (#2820).

A combination is one value per axis of [`AXES`]. [`run`] builds that pull request on a fake
GitHub, lets the quiet watch (`merging/view/quiet.py`, with its shepherd,
`merging/view/shepherding.py`) poll it once with every shepherd start refused, so that only
`started` says what `quiet.json` remembers, then applies the event and reads the outcome
columns of [`COLUMNS`]: what the watch says after it, whether it starts a shepherd, and what
`dispatch/stage.where` answers for the pull request now. The watch sees an event the way it
does in a batch: GitHub's next answer, polled; a ready or draft flip also as the log's line;
`watch` is a fresh watch on the same `quiet.json`.

The axes:

- `pr`: `draft` or `ready`;
- `label`: none (`-`), `queue` or `hold`;
- `record`: the newest trusted record: `none` (no record), `byhand` (one without a `Verdict:`
  line), or its verdict, `queue`, `round` or `hold`;
- `head`: where the pull request's head stands to that verdict: `on` it (or only merges
  followed), `past` it (commits of its own followed), `unread` (the compare failed), `-` for
  no verdict;
- `earlier`: the `round` records before the newest, `0` or `2` (the newest is then the third
  review: the cap, `stage.REVIEWS`);
- `owed`: whether the newest record's `Needs:` waits on a `Done:`;
- `started`: whether `quiet.json` remembers a shepherd started on this head.

The events: a `push` of the pull request's own commits; a `merge` of `main` in; a label added
(`+queue`, `+hold`) or the one it carries removed (`-label`); a record posted on the head now
(`rec:queue`, `rec:round`, `rec:hold`, and `rec:needs`, a `queue` that also asks a `Needs:`);
`ready` and `draft`; `watch`, the quiet watch starting again. Not crossed: `--no-shepherd`, a
read GitHub fails (both have tests of their own in `tests/view/`).
"""

from __future__ import annotations

import argparse
import copy
from unittest import mock

from dispatch import stage
from merging import state
from merging.verdict import standing
from merging.view import quiet

AXES = (
    ("pr", ("draft", "ready")),
    ("label", ("-", "queue", "hold")),
    ("record", ("none", "byhand", "queue", "round", "hold")),
    ("head", ("-", "on", "past", "unread")),
    ("earlier", ("0", "2")),
    ("owed", ("no", "yes")),
    ("started", ("no", "yes")),
    ("event", ("push", "merge", "+queue", "+hold", "-label", "rec:queue", "rec:round", "rec:hold",
               "rec:needs", "ready", "draft", "watch")),
)

COLUMNS = ("says", "starts", "where")

#: The head now, the one a push or a merge makes, and the one an older verdict was given on.
HEAD, NEXT, OLD = "a" * 40, "b" * 40, "c" * 40
BRIEF = "https://github.com/o/r/issues/9#issuecomment-1"

#: What each line the watch says is called in the `says` column, by a phrase only it carries.
SAYS = (("past its", "past"), ("owes:", "owes"), ("nothing queues it", "unqueued"),
        ("no review decision", "unreviewed"), ("held on", "held"), ("coder relaunched", "relaunch"))

LOG = {"ready": "queue: watch: #7 turned ready.", "draft": "queue: watch: #7 back to draft."}


class World:
    """One pull request (#7) on a fake GitHub, built from a combination."""

    def __init__(self, c: dict):
        self.draft, self.head, self.stamp = c["pr"] == "draft", HEAD, 0
        self.labels = [] if c["label"] == "-" else [c["label"]]
        self.comments: list[dict] = []
        for _ in range(int(c["earlier"])):
            self.post("round", OLD)
        if c["record"] != "none":
            word = None if c["record"] == "byhand" else c["record"]
            self.post(word, HEAD if c["head"] == "on" else OLD, c["owed"] == "yes")
        self.current = {"on": True, "past": False}.get(c["head"])

    def post(self, word: str | None, sha: str, needs: bool = False) -> None:
        lines = ["Independent review", "", "No findings."] + ["Needs: a desktop look"] * needs
        lines += [f"Round brief: {BRIEF}"] * (word == "round") + [f"Verdict: {word} on {sha[:7]}"] * bool(word)
        n = len(self.comments) + 1
        self.comments.append({"id": n, "body": "\n".join(lines), "author_association": "OWNER",
                              "created_at": f"2026-12-01T10:{n:02}:00Z", "html_url": f"https://x/#{n}"})

    def apply(self, event: str) -> None:
        self.stamp += 1
        if event in ("push", "merge"):
            self.head = NEXT
            self.current = (False if standing.said(self.comments) else None) if event == "push" else self.current
        elif event.startswith("+"):
            self.labels.append(event[1:])
        elif event == "-label":
            self.labels.clear()
        elif event.startswith("rec:"):
            word = event[4:]
            self.post("queue" if word == "needs" else word, self.head, word == "needs")
            self.current = True
        elif event in ("ready", "draft"):
            self.draft = event == "draft"

    def pull(self) -> dict:
        """The pull request as `queue.pulls.look_standing` reads it."""
        return {"number": 7, "state": "OPEN", "isDraft": self.draft, "headRefOid": self.head,
                "labels": [{"name": n} for n in self.labels], "files": [{"path": "src/a.rs"}],
                "standing": standing.standing(self.comments, self.current)}

    def listed(self) -> dict:
        return {"number": 7, "draft": self.draft, "head": {"sha": self.head}, "updated_at": f"u{self.stamp}"}


class Watch:
    """The quiet watch's effects on a [`World`]: what it says, the shepherds and coders it starts."""

    def __init__(self, world: World, path: str):
        self.world, self.path, self.said, self.started, self.status = world, path, [], [], 1

    def start(self, number: int) -> tuple[int, str]:
        self.started.append(number)
        return self.status, ""

    def stream(self) -> quiet.Quiet:
        w = self.world
        flock = argparse.Namespace(shepherd=self.start, ready=lambda n: (w.pull(), list(w.comments)),
                                   pulls=lambda: [w.listed()], thread=lambda n: list(w.comments),
                                   coders=lambda: [], waiting=set, coder=lambda issue: [])
        return quiet.Quiet(argparse.Namespace(
            after_merge=lambda n: [], drain=lambda: [], ready=flock.ready, bugs=lambda: [],
            main_runs=lambda: [], comments=lambda: [], say=self.said.append, path=self.path, shepherd=flock))


def says(line: str) -> str:
    return next((kind for phrase, kind in SAYS if phrase in line), line)


def run(c: dict) -> tuple[str, str, str]:
    """The outcome columns for combination `c`. `quiet.json` is kept in memory (`merging.state`
    patched): a disk write per poll made the sweep a minute long."""
    kept = {"quiet.json": {"shepherd": {"heads": {"7": HEAD}}}} if c["started"] == "yes" else {}
    with mock.patch.object(state, "read", lambda path: copy.deepcopy(kept.get(path))), \
         mock.patch.object(state, "write", lambda path, data: kept.update({path: copy.deepcopy(data)})):
        return outcome(c)


def outcome(c: dict) -> tuple[str, str, str]:
    world = World(c)
    watch = Watch(world, "quiet.json")
    stream = watch.stream()
    stream.poll()
    watch.said.clear(), watch.started.clear()
    watch.status = 0
    world.apply(c["event"])
    stream = watch.stream() if c["event"] == "watch" else stream
    if c["event"] in LOG:
        stream.line(LOG[c["event"]])
    stream.poll()
    found = stage.where({k: v for k, v in world.pull().items() if k != "standing"}, world.comments, world.current)
    where = "cap" if found.what == stage.STOP and "review cap" in found.why else found.what
    return "+".join(sorted(map(says, watch.said))) or "-", "start" if watch.started else "-", where
