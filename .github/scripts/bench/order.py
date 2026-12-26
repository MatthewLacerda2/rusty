"""Which legs a `make bench-ab` run takes, in what order, and which of them are worth
running (#3132).

`main` against one pull request is `main`, the head, `main` again. Three pull requests
on one scene took nine legs that way, six of them `main`, so several share their `main`
legs: `main`, each head in the order given, `main`. Past [`SHARED`] one more `main` leg
goes in the middle (`main a b main c d main`, an odd count putting the larger half
first), since a floor taken across many legs only gets wider. Each pull request is read
against the two `main` legs around it, so its table is the three folders a run of its
own would have had.

A leg is run only if a table can use it ([`needed`]): a head's leg needs the `main`
leg before it, and a closing `main` leg needs a head's leg that finished. For one pull
request that is stopping at the first failed leg; for several, a failed head costs its
own table and the rest go on.
"""

from __future__ import annotations

SHARED = 3  # the most heads between two `main` legs
MAIN, MID, AGAIN = "main", "main-mid", "main-again"


def groups(prs: list) -> list[list]:
    """`prs` as the runs of heads that share a pair of `main` legs."""
    if len(prs) <= SHARED:
        return [list(prs)]
    half = (len(prs) + 1) // 2
    return [list(prs[:half]), list(prs[half:])]


def mains(count: int) -> list[str]:
    """The `main` legs' names around `count` groups."""
    return [MAIN] + [MID] * (count - 1) + [AGAIN]


def around(grouped: list[list[str]]) -> dict[str, tuple[str, str]]:
    """Each head's leg name, and the names of the `main` legs before and after it."""
    names = mains(len(grouped))
    return {head: (names[i], names[i + 1]) for i, group in enumerate(grouped) for head in group}


def sequence(grouped: list[list]) -> list[tuple[str | None, object]]:
    """The legs in order: `(main leg's name, None)` or `(None, a head)`."""
    names = mains(len(grouped))
    out: list = [(names[0], None)]
    for i, group in enumerate(grouped):
        out += [(None, head) for head in group] + [(names[i + 1], None)]
    return out


def needed(grouped: list[list[str]], eligible=None):
    """`needed(leg, done)` for `legs.run` and `stress.run`: whether `leg` is worth running
    after `done` (`(leg, code)`s). `eligible`: the heads that may run at all (the yard
    skips one whose scene legs did not all finish), every one when `None`."""
    pairs = around(grouped)
    may = set(pairs) if eligible is None else set(eligible)

    def check(leg, done) -> bool:
        ok = {other.name for other, code in done if code == 0}
        if leg.name in pairs:
            return leg.name in may and pairs[leg.name][0] in ok
        opens = any(before == leg.name and head in may for head, (before, _) in pairs.items())
        closes = any(after == leg.name and head in ok for head, (_, after) in pairs.items())
        return opens or closes
    return check
