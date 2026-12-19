"""The model a pull request's review runs on: the coder's own (#2825).

The operator's decision: the reviewer runs on the model that wrote the code, not always on
Opus. The coder's model is the newest `Launch: <model id> (<reason>)` comment on an issue the
pull request closes, which `make coder` posts for a cloud coder and a local one alike
(`model.launch_line`, read back by `model.parse_launch`). A pull request with no such record
(a hand-written one, a comment nobody who can push wrote) is reviewed on Opus, and the answer says why.

`make review-level` prints the `subagent_type` this picks for `independent-review`, and
`make shepherd` launches its routine on the same model. A cheaper reviewer may pass what
Opus would catch; `make model-report` is where that shows.
"""

from __future__ import annotations

import ghrest
from dispatch import model

#: Said when no record names the coder's model.
NO_RECORD = "no `Launch:` record, Opus"


def launches(comments: list[dict]) -> list[tuple[str, model.Choice]]:
    """`(created_at, choice)` for each trusted comment opening on a `Launch:` line of a model that launches."""
    found = []
    for comment in comments:
        first = (comment.get("body") or "").strip().splitlines()[:1]
        parsed = model.parse_launch(first[0]) if first else None
        if parsed and ghrest.can_push(comment) and parsed.model in model.REVIEWERS:
            found.append((comment.get("created_at") or "", parsed))
    return found


def choose(pull: dict, comments_of) -> model.Choice:
    """The review's model and why, from the issues `pull` closes. `comments_of(n)` is issue
    `n`'s comments, `None` when GitHub did not answer (Opus, and it says so)."""
    found = []
    for ref in pull.get("closingIssuesReferences") or []:
        comments = comments_of(ref["number"])
        if comments is None:
            return model.Choice(model.MODEL, f"issue #{ref['number']}'s comments could not be read, Opus")
        found += launches(comments)
    if not found:
        return model.Choice(model.MODEL, NO_RECORD)
    at, coder = max(found, key=lambda f: f[0])
    return model.Choice(coder.model, f"the coder ran on {coder.model} ({coder.why})")


def subagent(choice: model.Choice) -> str:
    """The `subagent_type` of the `reviewer` definition pinned to `choice`'s model."""
    return model.REVIEWERS[choice.model]
