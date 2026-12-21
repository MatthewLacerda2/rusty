"""How each model's issues fared in review, by kind of issue (#2826).

The picker (`dispatch/model.py`) gives Sonnet and Haiku the work by default and
tightens where they fail; this is the record of what failed, read the same way
every time. It joins three things GitHub keeps, with nothing logged on the side:

- an issue's model: the `Launch:` line of its **first** launch comment
  ([`model.parse_launch`]); a coder keeps its model for every round, so a later
  launch is a round, never a new issue;
- its kind: its highest-priority kind label (`model.KINDS`), else `unlabelled`;
- its outcome, over the pull requests whose head branch starts `N-` (as
  `dispatch/sizes.py` reads them): the review records on them (`stage.reviews`),
  each record's `Findings:` line (`stage.findings`), and the review cap's
  note in the description (`stage.cap_note`).

A record written before the `Findings:` line existed is **unclassified**, never
a round with zero findings. The table counts only issues first launched at or after `since`; the checkpoint counts all of them.

**The checkpoint** ([`CHECKPOINT`]): once that many issues have run on Sonnet or
Haiku, each kind where one of them hit the cap or had a round that found a `bug`
on more than 1 in 4 of its issues, and on at least [`MINIMUM`] of its issues, is marked;
a kind under the minimum that would be marked is named with how many more it needs. The orchestrator moves a marked
kind up a model in the picker; nothing tightens before it. A signal, never a gate.
"""

from __future__ import annotations

import re
from dataclasses import astuple, dataclass

import ghrest
from dispatch import model, rebriefs, sizes, stage
from merging.verdict import reviewed, standing

#: Sonnet or Haiku issues that must have run before any kind is marked.
CHECKPOINT = 30
#: A kind is marked past this share of a model's issues in it (more than 1 in 4).
SHARE = 0.25
#: A kind needs this many of a model's issues before it can be marked: the smallest count where "over 1 in 4" is more than one issue.
MINIMUM = 4
UNLABELLED = "unlabelled"
#: The row a model's kinds are summed into, after them.
TOTAL = "total"
#: The line of a pull request description the review cap writes (`stage.cap_note`).
CAPPED = re.compile(r"^Stopped at the review cap\b", re.M)


@dataclass
class Row:
    """One model's issues of one kind."""

    issues: int = 0
    reviews: int = 0
    unclassified: int = 0  # reviews with no `Findings:` line
    bug_rounds: int = 0  # reviews whose `Findings:` counted a `bug`
    capped: int = 0  # issues with a pull request stopped at the cap
    flagged: int = 0  # issues that hit the cap or had a bug round
    merged: int = 0

    def __add__(self, other: Row) -> Row:
        """Field-by-field sum: a model's total over its kinds (reviews per issue is then all reviews over all issues)."""
        return Row(*(a + b for a, b in zip(astuple(self), astuple(other))))


def kind_of(labels: list[dict]) -> str:
    """An issue's kind label: the highest priority one, `documentation` last, else `unlabelled`."""
    names = {label.get("name") for label in labels or []}
    return next((kind for kind in (*model.PRIORITY, model.DOCUMENTATION) if kind in names), UNLABELLED)


def launches(comments: list[dict]) -> dict[int, dict]:
    """Each issue's first trusted `Launch:` comment, with the model it names."""
    first: dict[int, dict] = {}
    for comment in sorted(comments, key=lambda c: c.get("created_at", "")):
        number = rebriefs.issue_of(comment)
        line = (comment.get("body") or "").lstrip().split("\n", 1)[0]
        if number is None or number in first or not ghrest.can_push(comment) or (choice := model.parse_launch(line)) is None:
            continue
        first[number] = {"model": choice.model, "at": comment.get("created_at", "")}
    return first


def tally(comments: list[dict], issues: list[dict], pulls: list[dict], since: str = "") -> dict[tuple[str, str], Row]:
    """The rows by `(model id, kind)` for the issues first launched at or after `since`."""
    labels = {i["number"]: i.get("labels") or [] for i in issues if "pull_request" not in i}
    by_pull: dict[int, list[dict]] = {}
    for comment in comments:
        if (number := rebriefs.issue_of(comment)) is not None:
            by_pull.setdefault(number, []).append(comment)
    pulls_of: dict[int, list[dict]] = {}
    for pull in pulls:
        if (issue := sizes.issue_of(pull)) is not None:
            pulls_of.setdefault(issue, []).append(pull)
    rows: dict[tuple[str, str], Row] = {}
    for number, launched in launches(comments).items():
        if launched["at"] < since:
            continue
        row = rows.setdefault((launched["model"], kind_of(labels.get(number, []))), Row())
        row.issues += 1
        hit = False
        for pull in pulls_of.get(number, []):
            records = [c for c in standing.records(by_pull.get(pull["number"], []))
                       if reviewed.REVIEWED.match(reviewed.first_line(c.get("body") or ""))]
            row.reviews += len(records)
            for record in records:
                found = stage.findings(record.get("body") or "")
                row.unclassified += found is None
                bug = bool(found and found["bug"])
                row.bug_rounds += bug
                hit = hit or bug
            if CAPPED.search(pull.get("body") or ""):
                row.capped += 1
                hit = True
        row.flagged += hit
        row.merged += any(p.get("merged_at") for p in pulls_of.get(number, []))
    return rows


def _cheap(rows: dict[tuple[str, str], Row]) -> list[tuple[str, str, Row]]:
    """The Sonnet and Haiku rows, sorted by `(model, kind)`."""
    return [(m, k, r) for (m, k), r in sorted(rows.items()) if m in (model.SONNET, model.HAIKU)]


def marked(rows: dict[tuple[str, str], Row]) -> list[tuple[str, str, Row]] | None:
    """The `(model, kind)` pairs past [`SHARE`] with at least [`MINIMUM`] issues, `None` while fewer than [`CHECKPOINT`] issues ran on Sonnet or Haiku."""
    cheap = _cheap(rows)
    if sum(r.issues for _, _, r in cheap) < CHECKPOINT:
        return None
    return [(m, k, r) for m, k, r in cheap if r.issues >= MINIMUM and r.flagged > SHARE * r.issues]


def held(rows: dict[tuple[str, str], Row]) -> list[tuple[str, str, Row]]:
    """The Sonnet or Haiku pairs past [`SHARE`] that [`MINIMUM`] keeps unmarked, each short of issues."""
    return [(m, k, r) for m, k, r in _cheap(rows) if r.issues < MINIMUM and r.flagged > SHARE * r.issues]


def _line(name: str, kind: str, row: Row) -> str:
    """One table row: a kind's, or a model's `total` over its kinds."""
    return (f"{name:<18} {kind:<15} {row.issues:>6} {row.merged:>6} {row.reviews / row.issues:>13.2f} "
            f"{row.bug_rounds:>10} {row.capped:>6} {row.unclassified:>12}")


def report(rows: dict[tuple[str, str], Row], total: dict[tuple[str, str], Row] | None = None) -> str:
    """The table per model and kind over `rows` (the window), then the checkpoint's line over `total`.

    `total` is every issue since the picker landed (`Launch:` comments exist only since then), so the
    checkpoint counts the 30 and the shares across batches; it defaults to `rows`.
    """
    total = rows if total is None else total
    if not total:
        return "model report: no issue has a `Launch:` comment"
    if not rows:
        rows = {}
    lines = [f"{'model':<18} {'kind':<15} {'issues':>6} {'merged':>6} {'reviews/issue':>13} {'bug rounds':>10} "
             f"{'capped':>6} {'unclassified':>12}"]
    for name in sorted({name for name, _ in rows}):
        kinds = sorted((kind, row) for (model_name, kind), row in rows.items() if model_name == name)
        for kind, row in kinds:
            lines.append(_line(name, kind, row))
        lines.append(_line(name, TOTAL, sum((row for _, row in kinds), Row())))
    lines.append("unclassified: review records with no `Findings:` line, counted apart and never as zero findings")
    lines.append("checkpoint, over every issue since the picker landed, not only the window:")
    cheap = sum(r.issues for (m, _), r in total.items() if m in (model.SONNET, model.HAIKU))
    picked = marked(total)
    if picked is None:
        lines.append(f"checkpoint: {cheap} of {CHECKPOINT} Sonnet or Haiku issues have run: nothing tightens yet")
        return "\n".join(lines)
    short = held(total)
    if picked:
        lines.append(f"checkpoint: reached ({cheap} Sonnet or Haiku issues): move these kinds up a model in `model.choose`, "
                     "in a PR naming this table:")
        lines += [f"  MARK {m} {k}: {r.flagged} of {r.issues} issues hit the cap or a bug round" for m, k, r in picked]
    elif short:
        lines.append(f"checkpoint: reached ({cheap} Sonnet or Haiku issues): no kind marked yet")
    else:
        lines.append(f"checkpoint: reached ({cheap} Sonnet or Haiku issues): no kind past 1 in 4 hitting the cap or a bug round")
    for m, k, r in short:
        more = MINIMUM - r.issues
        lines.append(f"  {m} {k}: {r.flagged} of {r.issues} issues hit the cap or a bug round, under the minimum of {MINIMUM}: "
                     f"needs {more} more issue{'s' if more > 1 else ''} before it can be marked")
    return "\n".join(lines)
