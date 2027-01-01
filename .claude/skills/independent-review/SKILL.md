---
name: independent-review
description: Use before a rusty PR gets its go-ahead into the merge queue (a `Verdict: queue` line or the `queue` label) when it implements engine mechanism (renderer, shaders, physics, navigation, animation, the sim, scripting, the API surface), touches a stored format or determinism, changes CI or the merge path, or is a refactor — and whenever the user asks for an open or merged PR to be reviewed. Dispatches a fresh, read-only reviewer that never saw the coder's reasoning, then has the coder answer its findings.
---

# Independent Review

## Why it exists

The operator does not read the code (root `CLAUDE.md`, *The agent builds the
game; the developer directs*), so besides the gates a PR gets one outside read: this one. A coder
reviewing its own diff reviews what it meant to write, not what it wrote, and
the orchestrator who briefed it shares the brief's blind spots. The reviewer is
a separate agent that reads the PR the way an outsider would, and it is never
told what to think of it. **Everything below exists to keep the coder's bias out
of the reviewer.**

The review itself is Claude Code's `code-review` skill. It ships with Claude
Code and moves with every new model, so this skill only says when to run it,
how to dispatch it without bias, and what to do with what it finds; it never
restates how to review.

**The reviewer gives two answers, kept apart: can this merge as it is, yes or
no, and what could be improved**, a list graded `low`, `medium` or `high` that
never changes the answer. It does not look for defects in code the PR left alone:
one is reported only when this PR makes it reachable or worse. The prompt carries
the steering lists below and nothing that sends it hunting further.

**Who runs it.** The `shepherd` agent runs this loop for every pull request that
turns ready (`shepherd.md`, beside this file, has its steps; `make shepherd PR=<n>`
starts it, and `make queue-quiet` does so on its own). Where this skill says *the
orchestrator*, read *the shepherd*, or the orchestrator when it runs a review by
hand; what the shepherd may not decide reaches the orchestrator under a `Verdict:
hold`.

## When

Before the go-ahead (`issue-batch`, the orchestrator's read), when the PR
does **work the engine does itself**:

- **engine mechanism**: the renderer and `engine/shaders/`, physics,
  navigation, animation, the sim's systems and resources, the scripting VM and
  its sandbox, snyder and shadergen;
- **the API surface**: a Lua namespace added, or a function's behaviour changed;
- **a stored format or determinism**: the scene, prefab or save format, an asset
  cache or sidecar, anything a sim module reads that could carry a clock, an
  unseeded RNG or iteration order;
- **the development machinery**: `.github/workflows/` and the composite
  actions they call (`.github/actions/`), the `Makefile` gate
  verbs, the hooks, the merge path (`.github/scripts/merge-queue.py`,
  `merging/`, `mergeable.py`), or how a `tools/lint` gate decides;
- **an agent doc**: any `CLAUDE.md`, `.claude/skills/**` or `.claude/agents/**`,
  whoever wrote it, since it changes how every agent works;
- **a refactor**: code moved or reshaped across modules, whatever its size.

**No review** for what is standard, mechanical, or proved by a gate alone:
documentation (`docs/` and the README, never an agent doc); the editor's UI and egui; a mechanical merge of `main`; a size-cap split; a new lint rule whose
issue already names its flag and pass cases; adopting a cargo crate the way its
docs say, without reinventing anything; Dependabot bumps. When a PR is both, the
trigger wins.

And on demand: when the user asks for a PR to be reviewed, open or merged
(*Catching up on a merged PR*).

## Dispatch

- **A fresh local agent**: the `Agent` tool with the `subagent_type` that `make
  review-level PR=<n>` prints on its first line, and no `model` argument.
  **Every reviewer runs on Opus**, whatever model wrote the code (a reviewer on
  the coder's model shares its blind spots): `reviewer`, pinned in
  `.claude/agents/`. The definition pins the model whatever
  model orchestrates, and an argument would override it. **Never `"fork"`**: a fork inherits the orchestrator's context, and with it
  the bias this skill exists to avoid. The definition gives it its own worktree:
  `code-review` checks the PR out to read it, and in the shared main checkout
  that moves other agents' branches and leaves `prNNNN` branches behind. When
  the Agent tool does not list `reviewer` (the session started before the
  definition existed), restart the session rather than fall back to another
  type. `make reclaim` keeps a reviewer's worktree while the harness's lock's
  session lives, while a process runs in it, and for an hour after its last
  write, so it is the way to clear them. To free one sooner by hand, wait for
  its report and remove it by its own path, never by a pattern (an `agent-*`
  sweep removes a running reviewer's checkout and loses its report): the lock
  makes a plain `git worktree remove` refuse, so `git worktree remove -f -f
  <its path>`.
- **The prompt carries only what an outsider would get:** the PR number, the
  issue it closes, the steering for the PR's nature, and the template below.
  **Not** the brief, a summary of the change, the coder's rationale, what was
  already checked, which differences are "known and fine", or what you expect
  it to find. The PR description is fair game (it is what the author tells
  every reader), and the reviewer tests its claims rather than trusting them.
- **One reviewer per PR**, all dispatched in the same message when there are
  several.

### Level

`code-review` takes a review level; **every review is run at `medium`**. That is how
thorough the review is, not the model's effort: the reviewer runs on Opus at `low`,
Sonnet and Haiku agents at `medium` (`modelSettings` in `.claude/settings.json`; `effort:` in
each agent definition, `effortLevel` in `.claude/settings.json` as the fallback). Only the operator's own sessions run higher. Called without a level,
`code-review` reuses whatever was typed last in the session, so `medium` is
always passed.

What a high level used to buy goes into the prompt instead. **`make review-level
PR=<n>` names the paths where a miss costs most:** a stored format (scene,
prefab, save, asset cache), determinism, the scripting sandbox, the merge path,
the renderer, physics and the ECS. It reads them from the PR's own files on
GitHub against the table in `.github/scripts/dispatch/sensitive.py` (the one
`make coder`'s picker launches Opus by) and the `//! stored-format:` markers
modules carry (`tools/lint`'s `stored-format` rule fails a serde file format
without one). Paste those paths into the prompt as where to look hardest. A path
table cannot see everything (a stored format changed through a component's serde
fields, say), so the reviewer names any such path it finds itself. A path that
should be listed and is not is a missing marker or a missing row: add it.

### Prompt template

```
Review PR #<n> of MatthewLacerda2/rusty. It closes issue #<i>: read it with
`gh issue view <i> --comments`; it is what the PR is meant to deliver.
Read the root CLAUDE.md and any CLAUDE.md in a directory the PR touches first:
they hold the conventions the code must follow.

The effort level is `medium`. From `make review-level PR=<n>`:
<its output after the `subagent_type:` line, pasted whole; nothing when no path matched>
Read `gh pr diff <n>` first. If it touches a stored format (scene, prefab, save,
asset cache), determinism, the scripting sandbox (what a script may reach) or
the merge path where the paths above did not catch it, name that path and read
it hardest. Then run the `code-review` skill on PR #<n> (pass the PR number in
its arguments) at `medium`, without `--comment` and without
`--fix`, and wait for it to finish before you answer. Called without it, the
skill reviews the checkout's own local diff, which is not this PR: if what it
reviewed is not `gh pr diff <n>`, discard its findings and review that diff
yourself. You run in your own worktree: check out or fetch what you need
there, never in the main checkout (the repository root), which
other agents share. Read the PR **detached**, with no local branch name:
`git fetch origin pull/<n>/head && git checkout --detach FETCH_HEAD`. A named
branch (`pr<n>`, `pr<n>-review`) outlives your worktree in the shared
repository. You are read-only: no edits, commits, pushes or comments,
and no builds.

A ready PR has passed every gate its change can break (the build, clippy, the
tests of the crates it changes) before it was readied, and CI runs them all on its
head before it merges. Whether it
compiles or a test passes is not your question: spend the read on what the
tests cannot see (a case no test covers, a doc that now says the wrong thing,
an interaction with a system the diff does not name).

Give two answers, kept apart.
1. Can this merge as it is: yes or no. Yes when the job the issue asks for is
done, it all works, what it costs in performance is acceptable and there is no
relevant bug; in doubt, yes. No when one of those fails: the job is not done,
the cost is not acceptable, it crashes or has a big bug, or something that worked
no longer does. A break of determinism, of the script sandbox or of the merge
path's checks is a big bug. An edge case is a no only if something reaches it
today (a test game, a game made on the engine, or, for tooling, the work
itself): name which; one nothing has hit goes on the list. A wrong doc or
comment is never a no.
2. What could be improved in what this PR changed: each item `low`, `medium` or
`high` by how much it matters, a wrong doc marked `wrong doc`. The list never
changes the answer: a yes can carry a `high`. Report a defect in code the PR
left alone only when this PR makes it reachable or worse.

Look especially for: <the steering lists for the PR's nature, pasted whole>.

Start your answer with the level you ran at and why, in one line, then `Merge: yes`
or `Merge: no`. Under `Blockers:`, what made it a no, each with its path, symbol,
defect and failure scenario (inputs or state → wrong result or crash). Under
`Improvements:`, one line each, `- medium: <path>, <symbol>: <what>`, or `- none`.
Verify each item against the code before reporting it.
```

### Reread

A round's re-read reads the round, not the pull request again. The prompt
above, with these lines in place of everything from its *Read `gh pr diff <n>`
first* up to *Look especially for*:

```
This PR was reviewed at <verdict sha> and the answer was no, for these blockers,
pasted from the record: <the blockers, whole>. Read only what came after: `git
diff <verdict sha>..<head> -- . ':!*.lock'` (a merge of `main` in it is not this
PR's: read `git log --remerge-diff <verdict sha>..<head> --not origin/main` for its own
commits and what a merge changed by hand).
Ask only: does each blocker above stand fixed, and did these commits make a new
problem? Do not judge the rest of the job again: what the first read passed or
listed is not raised again, an improvement left undone is never a reason for a
second no, and a defect in older code counts only when they make it reachable or
worse. A new problem is a blocker only if it crashes, is a big bug (determinism,
the script sandbox and the merge path's checks included), breaks what worked,
undoes the job or costs unacceptably; an edge case only if something reaches it
today (name which); a wrong doc never; in doubt, no blocker.

Answer `Merge: yes` or `Merge: no`, then `Blockers:` (path, symbol, defect,
failure scenario) and `Improvements:` for what these commits added, one
`- low|medium|high: <path>, <symbol>: <what>` line each (`wrong doc:` where it
is one), or `- none`.
```

The paths are the first read's: run `make review-level` again only when the
round touched paths the first read did not.

### Steering, by nature

Paste every list whose trigger the PR hits.

- **Engine mechanism**: edge cases at zero, empty and huge (no entities, a
  degenerate mesh, a Dust2-sized level); every frame stage it runs in and the
  order modules `register`; what a hot-reload, Play/Stop snapshot or scene load
  does to its state; GPU resources freed and rebuilt on resize; work per frame
  that should be per change; Unity's behaviour where the issue was silent.
- **What is drawn** (the renderer, `engine/shaders/`, materials, post effects,
  lighting, UI, editor panels): the PR description carries a `Looked at` line
  (`issue-batch/cloud-brief.md`) naming the scene, what was rendered
  before and after and what was seen. You do not build, so you do not
  re-render: check only that the line is there and covers what the diff
  changes. A missing line, or one that skips a change the diff makes visible,
  is a finding. No gate plays a test game, so check the choice too: the line names the
  game that covers the change (`docs/testing.md`, *Which game proves which part*), or says why
  none does.
  A diff under `engine/shaders/` also carries the flagged rows of `make shader-cost
  BASE=origin/main` (or says none were flagged); a missing line is a finding, and
  a flagged row with no desktop measurement named under *For a human* is one too.
  A change to the opaque pass's shader, or another every-pixel shader, owes a
  desktop time **with each feature it adds off as well as on**: the still-scene
  budget (`docs/testing.md`) counts work, not GPU time inside a pass, so a
  missing off-side time is a finding.
- **API surface**: `docs/api/` matches what the code does, not only what exists;
  errors a script can trigger reach the console instead of a panic; argument
  shapes match the namespace's siblings; the editor can do the same thing.
- **Stored format / determinism**: no migration, legacy alias or compatibility
  shim is owed (CLAUDE.md, *Backward compatibility is not a concern*), so one
  the PR adds must pay for itself beyond old files; what is saved is
  references and values, never GPU or derived state; iteration order, clocks
  and RNG seeds in anything the sim reads; the same seed and inputs give the
  same frames.
- **Development machinery**: a red gate still fails the job; triggers still
  fire (drafts, paths, Markdown-only PRs); required check names unchanged;
  `make gates` and CI still run the same command; the queue cannot merge an
  unchecked head, skip a PR silently, or loop; a script still runs from a cloud
  session.
- **Agent docs**: each rule still agrees with the root `CLAUDE.md` and the skills
  it touches; a skill still names a verb, flag or path that exists; each line
  states the rule without its history (the `agent-docs` lint holds the form);
  no doc now tells an agent to do something a gate or hook refuses.
- **Refactor**: same output for the same input; callers left on the old path;
  the public API unchanged; moved code still tested; dead code left behind;
  scope beyond the refactor; the layer table still true.

## Answering the findings

**Wait for the whole report.** A reviewer that answers while its `code-review`
pass still runs sends the rest as a late addendum, after the re-brief. The
template asks it to wait; if an addendum lands anyway after a re-brief whose
routine hasn't fired, disable that routine (`RemoteTrigger` `update` with
`{"enabled": false}`) and post one combined `Brief`.

The reviewer can be wrong, so the orchestrator checks every item against the
code first, then:

0. **Sort them by the prompt template's two answers**: a **blocker** is what makes
   it a no; everything else true is an **improvement**. A defect outside the PR
   becomes an `agent` issue only when it is a crash, data loss, an escape from the
   sandbox or a break of determinism that someone can reach (CLAUDE.md, *An agent
   files what someone hit*); anything less is dropped.
1. **A no goes back to the coder**, never to the orchestrator's own hands: a
   local coder is resumed with `SendMessage`; a cloud coder gets a new `Brief`
   comment and a fresh routine (`issue-batch`, *The brief is a comment on the
   issue*). It carries the blockers, which the coder must fix, and apart from them
   the improvements, which it may (a wrong doc aside): fix, leave, file (by the
   root `CLAUDE.md`'s bar) or tell the operator. A blocker declined gets its
   reason. One that needs a decision no rule settles goes to the user on the
   `Decisions for the operator` issue, with a recommendation: one that can be
   undone is sent back to the coder as the decision taken; one that cannot sends
   the PR to draft, naming it.
   **On a yes it merges right away**, since a new commit would void the verdict:
   the orchestrator makes the coder's choice on the improvements when it reads
   the record. A wrong doc is always fixed: in the round when there is one, else
   after the merge in a documentation PR, which needs no issue and may collect
   several.
2. **One PR comment, headed `Independent review`**, is the record that the review
   happened: each blocker and what became of it (fixed with its commit, sent back,
   sent to the user, or filed as an `agent` issue with its number), one machine
   line counting them by kind,
   `Findings: bug <n>, edge <n>, tests <n>, paperwork <n>, scope <n>, perf <n>`
   (`bug`: a case the issue asked for and the code missed; `edge`: one it did not
   spell out), then `Improvements:` with one line each,
   `- medium: <path>, <symbol>: <what>`, or `- none`. `Findings:` counts only what
   made it a no, so a `queue` is all zeros and a `round` is not (a `hold` is
   either); `stage.record` refuses anything else, `make model-report` counts it,
   and a `No review:` waiver needs none. **The merge queue reads it**
   (`.github/scripts/merging/verdict/reviewed.py`): it hands back, before any
   push, a code PR with no comment whose first line is `Independent review…`
   or `No review: <why>` (the written exemption for a PR under *No review*,
   its reason on the same line). Only a comment by someone who can push counts;
   a PR of non-agent Markdown that CI counts as non-code, and Dependabot's cargo bumps
   (`dependabot/cargo/…`), need neither; its Actions bumps edit workflows and
   do. **The queue does not read the outcomes, it reads the verdict**: the
   record ends with one line of its own, `Verdict: queue on <sha>` (yes, the
   head reviewed), `Verdict: round on <sha>` (no, sent back) or `Verdict: hold on <sha>` (a decision for the user), and a
   `queue` takes the PR with no label while its head is that sha or only merges
   followed it, none carrying a change of its own (`ci-merge`, *The merge, one tested tree at a time*). The
   outcomes of a later round are a new comment headed `Independent review`
   with its own verdict line; the newest wins. **Three reviews at most**: post the record
   with `make shepherd PR=<n> ARGS='--record <file> --verdict <word> --reviewed <sha> --post'`,
   which turns the pull request to draft when a third does not say `queue`
   (`dispatch/stage.py` `REVIEWS`). A measurement that must exist
   before it merges (a desktop measurement, a GPU test on the operator's
   adapter) is a `Needs: <what>` line, which keeps it out until a comment says
   `Done: <what>`. One the PR description asks for goes into the record too,
   word for word, unless a `Done:` by someone who can push already answered it: the
   queue reads only the record's lines, and a `Needs:` it reads again is owed again. **A record lists everything still
   owed**: it replaces the older record's `Needs:` lines, so one it leaves out is no longer owed. A look, a listen or a taste call is never a `Needs:`: it stays
   under the PR's *For a human* heading, which holds nothing (`issue-batch`, *A
   human check is never a merge hold*). The newest record decides: one without a verdict line counts
   as the review record and means no verdict, so an older `queue` does not
   survive it and the go-ahead is left to the `queue` label. It reports, it never instructs: "sent back to the coder", never
   "fix in this branch" or where the new `Brief` is. A readied session still
   subscribed to the PR reads an instruction there as work, and races the fresh
   session.
   **A pre-existing finding is classed before it is filed** (`issue-batch`,
   *Filing a bug*): the earlier cases of its kind, and whether it is a case or a
   symptom with the fix that scales. One of a kind that already has an open root
   issue goes **on that issue**, as a comment, never into a new one.
3. When the fixes rework the logic substantially, one more reviewer reads the
   new diff. Otherwise one round is the review.
4. Then the go-ahead: the `Verdict: queue` line, with no blocker open. The
   review does not replace the gates or CI; it runs before the queue.

## Catching up on a merged PR

Same dispatch, on the merged PR's number. Its fixes go in a **new PR** off
`main` (or an issue, when they are larger than a fix), whose description names
the reviewed PR; the `Independent review` comment goes on the reviewed PR and
links the fix.

## Common mistakes

- Dispatching `general-purpose`, or passing `model`: the reviewer then runs on
  whatever model orchestrates, not Opus; so does a
  `subagent_type` other than the one `make review-level` printed.
- Writing `Verdict: queue` (or labelling `queue`) while a blocker is open:
  the queue reads the verdict line (step 2), never the findings; a
  record posted while the coder still fixes says `Verdict: round`.
- A verdict line with anything else on it (`**Verdict: queue on abc1234**`, a
  trailing note): the queue reads only the bare line, so it counts as none.
- A reviewer that checks the PR out into a named branch (`pr<n>`,
  `pr<n>rev`, …): the worktree goes, the branch stays in the shared
  repository. The prompt says to read it detached; `make reclaim`
  deletes the ones that slip through.
