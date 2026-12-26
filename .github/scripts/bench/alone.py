"""One timing with the machine to itself (#3131): in turn with the merge queue, watched
for a compiler while it runs, and taken again once when one ran beside it.

`refuse.settle` looks between legs only, so a build that started **during** a leg
was seen after the harm: a merge queue's `cargo check` beside PR #3113's leg
spread that leg's `renderer_ms` from 4.48 to 5.39 ms and the run was repeated by
hand. The queue now waits for the leg (`merging/timed.py`), but it goes on past
its limit, and nothing holds back a coder's or another project's build.

What marks a timing disturbed is a compiler ([`refuse.compilers`]) in two samples
in a row, taken as the timing starts, every [`EVERY`] s and as it ends: a build
lasts, and a formatter gone within a second or two (the queue's pre-push hook)
does not move a leg of minutes, so it does not cost one. A bench is not looked
for here: the timing's own process is one.
"""

from __future__ import annotations

import threading

from merging import timed

from bench import refuse

EVERY = 2.0


def watched(go, find) -> tuple[int, list[str]]:
    """`go()`'s exit code, and the compilers that ran beside it: `find()`'s finds from
    every two samples in a row that both found one (`[]` for an undisturbed timing)."""
    samples, over = [find()], threading.Event()

    def sample():
        while not over.wait(EVERY):
            samples.append(find())

    thread = threading.Thread(target=sample, daemon=True)
    thread.start()
    try:
        code = go()
    finally:
        over.set()
        thread.join()
    samples.append(find())
    seen = [name for a, b in zip(samples, samples[1:]) if a and b for name in (*a, *b)]
    return code, list(dict.fromkeys(seen))


class Alone:
    """Runs each leg or yard run of a `bench-ab` run; `notes` are the table's header lines
    on the disturbed ones.

    `common`: the repository's git directory, for the leg lock. `find()`: the compilers on
    the machine. `retime`: `False` under `FORCE=1`, where a build may hold the whole run
    and timing each leg twice would double it."""

    def __init__(self, common, find, say, retime: bool = True):
        self.common, self.find, self.say, self.retime = common, find, say, retime
        self.notes: list[str] = []
        self.about: list[tuple[str, str]] = []  # each note with the timing it is about

    def __call__(self, what: str, before, go) -> tuple[str | None, int | None]:
        """`(None, code)` once `go()` has timed `what`, or `(refusal, None)` when `before()`
        refuses the first attempt (asked with the leg lock held, before each); a refused
        second attempt leaves the first standing, noted."""
        first: list[str] = []
        while True:
            with timed.leg(self.common, self.say, refuse.LIMIT):
                said = before()
                if said and not first:
                    return said, None
                if said:  # the first attempt exited 0 and its reports are on disk: it stands
                    self.note(first, what, f"could not be timed again ({said.splitlines()[0]}), "
                                           "so its numbers are not to be trusted")
                    return None, 0
                code, seen = watched(go, self.find)
            if code != 0:
                return None, code
            if first:
                self.note(first, what, "timed again")
                if seen:
                    self.note(seen, what, "disturbed again, so its numbers are not to be trusted")
                return None, code
            if not seen:
                return None, code
            if not self.retime:
                self.note(seen, what, "not timed again under FORCE=1, so its numbers are not to be trusted")
                return None, code
            self.say(f"bench-ab: {', '.join(seen)} ran beside {what}: timing it again")
            first = seen

    def note(self, seen: list[str], what: str, then: str) -> None:
        self.notes.append(f"- **disturbed**: {', '.join(seen)} ran beside {what}: {then}")
        self.about.append((what, self.notes[-1]))
