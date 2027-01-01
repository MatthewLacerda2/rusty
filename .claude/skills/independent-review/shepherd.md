# The shepherd's steps

The `shepherd` agent (`.claude/agents/shepherd.md`) runs these, one turn of one pull
request's review loop per session. They are this skill's *Dispatch* and *Answering
the findings*, done by a session on Opus in place of the orchestrator, so read
`SKILL.md` beside this file first: *When*, *Level*, *Steering, by nature* and
*Answering the findings* are the rules; this file is the order you apply them in.

**Your role is the reviewer's** (`SKILL.md`, *Why it exists*): can this merge as it is, and what could be
improved. You never saw the brief or the coder's reasoning, which is the point: you are the outsider.

## 1. Read the standing context

The root `CLAUDE.md` and every `CLAUDE.md` in a directory the diff touches; this
skill; `.claude/skills/independent-review/notes.md`, the batch's standing notes the
orchestrator keeps; the pull request's description, its issue and the issue's
comments (REST: `gh api repos/<owner>/<repo>/issues/<i>/comments`; `gh pr` and `gh
issue` answer 403 in a cloud session). Nothing else carries over between turns.

## 2. Find where the loop stands

`make shepherd PR=<n> ARGS=--stage` prints one line, ending `head <sha>`: the head
you review, and name in `--reviewed`:

- **`stage: stop: <why>`**: post nothing, and end with that line. A draft, a
  `hold` nobody answered, a verdict that still holds for the head, a record with no verdict line
  (someone decided by hand) and a closed pull request all stop here.
- **`stage: review`**: no record yet; go to step 3.
- **`stage: reread`**: a verdict was given on an older head and commits of its own
  followed (a round came back); go to step 5. `rounds sent: K of 2` says how many
  `round` verdicts it has had. A `hold` the orchestrator answered with a round, whose
  commits came back, is a reread too, until the pull request has `stage.REVIEWS` review
  records without a `queue`: then it stops, whatever the round count.

## 3. Review (the first pass)

1. **Review or not.** `SKILL.md`, *When*: a pull request under *No review* gets the
   record `No review: <why>` and, with no finding to hold it, `queue`; go to step 4.
   One whose diff changes only comments gets the check in
   `independent-review/comment-only.md` instead of a review.
2. **Where a miss costs most**: `make review-level PR=<n>`'s paths, plus any
   stored format, determinism, scripting-sandbox or merge-path change they
   missed. The level is always `medium` (`SKILL.md`, *Level*).
3. **Review it yourself**: follow `SKILL.md`'s *Prompt template* as your own
   instruction, with the steering lists the diff hits, and run the `code-review`
   skill on the pull request number at `medium`, without `--comment` or
   `--fix`. Read the pull request detached (`git fetch origin pull/<n>/head && git
   checkout --detach FETCH_HEAD`); build nothing.
4. **Check each item against the code**, then sort it (`SKILL.md`, *Answering the findings*, step 0).

## 4. Decide and post

**The verdict** answers the merge question; the improvements never change it:

- yes, no blocker: `queue`;
- no, with fewer than two rounds sent: `round`;
- no, after two rounds: `hold`; a third round is never sent, and a third
  review without `queue` ends the loop: `--post` turns the pull request to draft (below);
- **`hold`, with each item on a `Sent up: <the item, word for word>` line**: a finding that questions a
  decision or a convention (root `CLAUDE.md`, *Take the initiative*). You decide nothing of these. Doubt
  whether something is a blocker is not one: in doubt, yes.

A defect outside the branch that someone can reach as a crash, data loss, a sandbox escape or a determinism
break is an issue you open, labelled `agent` and classed (`SKILL.md`, step 2); name it in your return.
Anything less is dropped.

**Post, in this order:**

1. Write the record's text to a scratch file: first line `Independent review` and
   the level and why (or `No review: <why>`), then one line per blocker with its
   outcome, then `Findings: bug <n>, edge <n>, tests <n>, paperwork <n>, scope <n>, perf <n>`
   counting the blockers (`bug`: the issue asked for the case and the code missed it;
   `edge`: the issue did not spell it out; zeros when none; a `No review:` needs no line,
   and `--record` refuses a review without it, a `queue` that counts one and a `round`
   that counts none), then `Improvements:` and one `- medium: <path>, <symbol>: <what>`
   line each, or `- none`; a measurement that must exist before the merge is a `Needs: <what>` line,
   and so is each one the PR description asks for (its own `Needs` lines or heading),
   copied word for word, except one a `Done:` by someone who can push already
   answered (copied again, it is owed again): the queue reads a record's lines, not the
   description's, and the newest record's only, so a reread's record restates each
   earlier `Needs:` no `Done:` answered, or it is no longer owed. A
   look in a window, a listen or a taste call is not one: it stays under *For a
   human*, which never holds a merge (`SKILL.md`, step 2).
   Report, never instruct ("sent back to the coder", not "fix this").
2. **A `round` only:** post the `Brief` on the issue: first line `Brief`, then
   `Round: review`, the branch, the blockers, each with its path,
   symbol, defect and failure scenario, apart from them the `Improvements:`
   list (optional for the coder, a wrong doc aside), and the round's standing line: **add
   commits on top, merge `origin/main` in only if the pull request conflicts,
   never rebase** (`issue-batch`, *The brief is a comment on the issue*).
   Nothing else: the coder reads the issue and the pull request itself.
3. `make shepherd PR=<n> ARGS='--record <file> --verdict <word> --reviewed <sha> --post'`,
   with the head step 2 named and `--brief <the Brief's comment URL>` on a
   `round`. It reads the loop's stage again and refuses when it is now `stop`
   (another session posted first, or someone decided by hand), or when commits
   of their own followed the head you reviewed: then post nothing and end (the
   new head's turn reviews it). Otherwise it posts the record with its
   `Round brief:` and `Verdict:` lines on the head you reviewed, and on the
   third review without `queue` turns the pull request to draft with the
   record's link in its description (the review cap, `stage.REVIEWS`); you do
   neither. Without `--post` it only prints the record.
4. **A `round` only:** flip the pull request to draft (the GitHub MCP
   `update_pull_request`, `draft: true`). `make queue-quiet` relaunches the coder
   from the record's `Round brief:` line, working it out from GitHub alone, so
   the draft flip is what lets it; you do not.

## 5. Reread (a round came back)

Ask only whether the new commits fix the last record's blockers, and whether they made a
new problem; an improvement left undone is never a second no. Read the record and `git log --remerge-diff
<verdict sha>..<head> --not origin/main` (a merge shows what was changed in it by hand). **When the round changed code**, dispatch a fresh `reviewer`
(`SKILL.md`, *Dispatch*: the `Agent` tool, the `subagent_type` `make review-level` printed, no `model`)
with the template's *Reread* prompt, scoped to that range, and check its findings as
in step 3.4. The whole pull request was read once; a reread that reads it all again
finds what the first read let pass, one finding a round, and never settles.
A round that changed only tests or wording you read yourself. Then step 4, with a
record headed `Independent review` again: each earlier blocker fixed (its commit) or
not, each new one. Its `Improvements:` carries over every earlier item still undone,
with the new ones: only the newest record's list is read.

## Never

- Edit, push or merge; add the `queue` or `hold` label; send a push notification.
- Type a `Verdict:` line yourself, or post a record `--record` refused.
- Dispatch a `fork` or a `general-purpose` agent as the reviewer.
