"""Whether a pull request owes a fix proof, and the exception it may take.

It owes one when an issue it closes carries the `bug` label. GitHub's
`closingIssuesReferences` is GraphQL, which a cloud session cannot reach, so the
closing keywords in the description stand in for it (`ghrest.pull`), as they do
for the merge path. The exception is a line of its own in the description,
`Fix proof: none: <why>`, with a reason: a GPU-only or real-window bug a
container cannot reproduce, or a fix whose test is the existing suite.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from typing import Callable

import ghrest

EXCEPTION = re.compile(r"^[ \t]*Fix proof:[ \t]*none:[ \t]*(\S[^\n]*?)[ \t]*$", re.M | re.I)
BUG = "bug"


@dataclass(frozen=True)
class Decision:
    """`prove` is whether the tests must be run; `why` is the line that says so."""

    prove: bool
    why: str


def decide(rest: dict, labels_of: Callable[[int], list[str] | None]) -> Decision:
    """A REST pull request's [`Decision`]; `labels_of(n)` is issue `n`'s label
    names, `None` when it could not be read (that fails toward proving)."""
    number = rest.get("number")
    closes = [ref["number"] for ref in ghrest.pull(rest)["closingIssuesReferences"]]
    bugs, unread = [], []
    for n in closes:
        labels = labels_of(n)
        if labels is None:
            unread.append(n)
        elif BUG in labels:
            bugs.append(n)
    if not bugs and not unread:
        said = ", ".join(f"#{n}" for n in closes) or "no issue"
        return Decision(False, f"fix-proof: #{number} closes {said}, none labelled `{BUG}`: nothing to prove.")
    exception = EXCEPTION.search(rest.get("body") or "")
    if exception:
        return Decision(False, f"fix-proof: #{number} takes the exception: Fix proof: none: {exception.group(1)}")
    which = ", ".join(f"#{n}" for n in bugs) or "nothing labelled bug"
    extra = f" (labels of {', '.join(f'#{n}' for n in unread)} unread, so proving)" if unread else ""
    return Decision(True, f"fix-proof: #{number} closes {which}{extra}: its new and changed tests must fail on the merge base.")
