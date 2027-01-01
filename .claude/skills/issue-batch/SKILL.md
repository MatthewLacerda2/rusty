---
name: issue-batch
description: Run a set of issues from board to merged — how many branches at once, which ones can safely run together, worktrees, re-reading the board, and the cleanup and local rebuild that finish a batch. Use when starting work on one or more issues, when deciding what to start next, or when told to "do the issues".
---

# Working a batch of issues

The user writes many issues and asks for them in batches, leaving how many and in
what order to you. CLAUDE.md holds the rules a batch runs on (the limits per kind
of agent, one worktree per branch, stage labels, branch names, draft on the first
commit); `cloud-brief.md` holds what every coder
follows; `ci-merge` holds the merge queue. This skill is how the orchestrator runs
a batch on top of them.

When in doubt mid-batch, write a comment on the issue and resume the work where
possible, rather than asking in the chat and spending the night waiting for an
answer. A conversation that plans issues doesn't wait: ask its questions right away.

## The board's signals

- **An assigned issue is in progress; an unassigned one is fair game.** Assign the
  user the moment work on an issue begins.
- **`planning` and `human` are the only stops**; nothing overrides them, and an
  unlabelled issue is ready. When each comes off: CLAUDE.md, *A stage label is the
  only absolute stop*. `make board` flags a `human` issue whose body's first line is not `Human: <reason>`,
  blind to who wrote one (every session posts as the operator).
- **How an issue reads is the writer's call**; the repo's rules about issues are
  CLAUDE.md's *Issues, labels & priority*. A bug or doc fix is filed without
  `planning` and merged like any other ready PR.

## How many coders, and why

The limits are CLAUDE.md's; the reasons are here, so they are kept, not re-argued.

- **Cloud coders ≤5**, paced by how many diffs one orchestrator can read: review,
  not coder count, is the bottleneck. A sixth `make coder` waits its turn in a line.
  **A lower cap** is one untracked file beside the line, set by `make coders
  ARGS='--cap N'` (N from 1 to 5; 5 lifts it), and read by `make coder`, `make
  coders` and its pass alike (`dispatch/cap.py`); the count then reads `running N
  of CAP (the cap; the limit is 5)`. A ready pull request in review holds its slot
  until it has the go-ahead (the `queue` label, or its newest review record's
  `Verdict: queue`), since a round relaunches its coder into that slot.
  A `Round:` brief holds its issue's slot for 10 minutes against first launches
  only; between rounds the free slots go in line order.
- **Local coders ≤2**: the queue lands one tested tree per CI run, so a third
  finishes nothing sooner.
- **Read-only agents** (research, review, planning) **without limit**: they build nothing.
- **Who runs on what.** The orchestrator runs on whatever model the operator
  picked; everything that writes or judges code runs on a model its definition
  pins, so the choice never follows the orchestrator's. `make coder` picks a
  coder's, cloud or local, from the issue (`dispatch/model.py`, `model.choose`), first match
  wins: a `Model:` line in the body (a whole line `Model: <word>` outside a fenced
  block, the word `haiku`, `sonnet` or `opus`; the operator's decision, which an
  orchestrator never adds on its own); a model label (two are refused); Opus for
  the `architecture` label, for a path the body names under `make review-level`'s
  table (`dispatch/sensitive.py`, with the `stored-format` markers) or for a path
  whose directory `main` lacks (a new module); Haiku for a documentation-only issue
  forced to a coder; else Sonnet. Only Opus, Sonnet and Haiku launch: Opus at
  `low`, Sonnet and Haiku at `medium` (`modelSettings` in `.claude/settings.json`, which a cloud session reads for its model; a routine names no effort); Fable, `xhigh` and `max` are refused, never clamped. The coder
  keeps its model for every round. `ARGS=--dry-run` says which model and why (which
  rule, which path); a real launch posts `Launch: <model id> at <effort> (<reason>)` on the
  issue, with the routine and the brief, the record the model report reads. **Three
  reviews at most**: the third without `Verdict: queue` turns the pull request to
  draft and `make coder` refuses a further `Round: review` (`ARGS=--force` launches
  anyway; `dispatch/stage.py` `REVIEWS`). An issue whose only kind label is
  `documentation`, with no model label or `Model:` line, is not dispatched: the
  orchestrator writes it (`ARGS=--force` launches a Haiku coder anyway, unless the body names a risk). The `Agent` tool's types are in `.claude/agents/`: a local coder on **the model the picker names** (`coder` on Opus,
  `coder-sonnet`, `coder-haiku`: `make coder ISSUE=<n> ARGS=--local` prints the `subagent_type` and posts the same
  `Launch:` record), the reviewer on **Opus** whatever the coder's model (`reviewer`;
  `make review-level PR=<n>` prints the `subagent_type`, `make shepherd` launches on Opus), `merge-fixer` (a hand-back's
  mechanical fix) on Haiku and `sketcher` (a throwaway scene or prototype) on
  Sonnet; `agent-docs` holds the pins (`agent_docs::agent::PINS`) and refuses any
  `model:` but `opus`, `sonnet` or `haiku` and any effort past `high`, in the
  definitions and `.claude/settings.json` alike.
  Dispatch them by `subagent_type` and never pass `model`, which would override
  the pin. The orchestrator's own quick read-only searches run on what it picks.
- **Model labels.** Sonnet is the default, so an issue carries a label only where
  the writer reads more than the picker can. Whoever writes an issue sets one when
  filing it, and the orchestrator again before its brief. **Label from the two
  ends**: `haiku` where the code already shows how, `opus` where the shape is still
  open or a miss costs most; Sonnet is everything between, **hard and large work
  included**: it is not a tier for the easy. Haiku's misses are predictable (the
  core right, the tail of a list dropped), so a precise plan moves work to it, not
  a small diff.
  - **`haiku`: the code already shows how.** The issue can name what the change
    follows (a sibling on `main` by symbol or path, or the Unity behaviour it
    copies) and the tests that prove it, and leaves nothing to design, find out or
    measure, whatever the path: one more of a kind that exists (an option on an API call with its
    doc, a property beside its siblings on a component, a registry row); a bug
    that is a *case*, its cause named, in one module; tests for behaviour that
    exists; a message, CLI help, a doc edit, a rename, a config change, a
    dependency bump; a change across layers when a sibling on `main` already
    crosses the same ones (a debug view mode: its table row, shader branch, docs
    row and tests). An issue that fits but does not name its sibling and tests
    gets them written in before the label. A `haiku` brief lists each test by
    name and each place the change reaches beyond the named files (a doc that
    restates it, another caller): Haiku gets the core right and drops the list's
    tail.
  - **Never `haiku`, whatever the size**: logic where several states combine (a
    small fix to the merge tooling's states is the model case); a bug whose cause
    is not known yet; performance work, which is a measurement and a judgement; a
    change across layers no sibling shows; an open decision.
  - **`opus`** where the coder has to find the answer, not build it: a design or a
    decision the issue leaves open, a bug whose cause is not known, a rework of an
    existing system whose new shape is not written down. Size alone is no reason,
    and neither is being a stage of a new system: a stage whose decisions its
    parent settles is Sonnet's.
  - **`sonnet`** to overrule a risk signal that does not fit the work: a path named
    only as context, or a new directory for a stage whose design is settled.

  Issues name code by path and symbol, which is what the risk rule reads, so name
  the paths a change touches; a brief's required `Touches:` line is read by the
  picker too (`make coder` refuses a brief without one; a `Round:` brief inherits
  the first's), and no other line of the brief is. The review rule does not change
  with the label: `independent-review` decides as before (`make review-level` only
  names the paths a review reads closest).
- **A `haiku` or `sonnet` issue rides in a branch in flight** when it edits files that branch
  already edits: that branch's brief takes it, and its PR closes both (a
  `Closes #N` line each), so no second coder, conflict or CI round is paid.
  Otherwise it gets its own coder.
- **One worktree per branch**, under `.claude/worktrees/`, off the latest `main`,
  removed the moment it merges. **Never a shared `CARGO_TARGET_DIR`**: worktrees
  overwrite each other's artifacts, and a green gate stops meaning this branch
  compiled.

## What runs together: file collision, not count

Merging is serialized, one tested tree at a time, but the queue tests up to four
pull requests together on one tree (a merge train, `ci-merge`): a branch that
merges cleanly onto `main` and the others rides without being touched. One that
conflicts with a branch merged ahead of it is not: it pays an update (a merge of
`main` into it) and its own CI round alone. Over separate files that never happens;
over shared code it is a session of conflict resolution. **Before starting a branch, ask whether it edits
the same types as one in flight.** Spread across modules (physics, UI,
navigation, audio, CI) at once; within one module, run one branch at a time.

The files every feature appends to, where two branches at once is the case to
avoid:

- `crates/components/src/registry.rs`'s `first_class!` rows: one sorted line per
  component, from which `Entity`, the `World` accessors, `ComponentKind`, the
  dependency dispatch, `KINDS`, the snapshot and the Add Component menu are
  generated, so two component branches touch different lines; what still
  collides is each one's hand-written rows (`inspect!`, `snapshot!`,
  `AddEntry`) when they share an area file;
- `crates/edit/src/serialize.rs`'s `apply`: every saved `Scene` field adds a line
  to it, so two such branches pass clippy's 50-line cap there;
- `crates/script/src/api/mod.rs`, `crates/script/src/scripting/callbacks.rs`;
- `crates/app/src/registry.rs`'s `build()`, where order *is* execution order, so a merge
  that reorders it changes behaviour silently;
- `docs/api/index.md`, `docs/api/Scene.md`'s component list,
  `docs/linting.md` (a rule's table row and section; both are kept sorted under
  markers, so two rules land on different lines);
- `Cargo.toml` / `Cargo.lock`: one owner per wave. Name the owner in every
  sibling's brief ("stay out of `Cargo.toml`"); the watch holds a second one
  anyway.

Where order means nothing, a list is kept sorted under a `// sorted: <why>` marker
(the `sorted` rule), so parallel entries land on different lines; reach for
the marker when a new append-only list appears.

**Many instances of one kind: a registry first.** Pairwise, an issue
that adds one more effect, component, lint rule or namespace is "one more row";
six of them are a serial chain of conflicts. So before briefing, group the
batch's issues by what they add. When three or more add an instance of one kind,
and each would edit a shared struct, shader body, match arm or list rather than
add its own file plus one sorted row, the batch's first issue makes that kind a
registry: filed before any of them is briefed, and `Blocked by` on each. The
model is `crates/render/src/CLAUDE.md`, *Adding a post effect*, with the `// sorted:`
marker. No check holds this: it is read from issues before any code exists.

**Split by responsibility, not by parallelism.** Sub-issues that all touch the
same type are one branch: a first-class component's four axes are one change the
completeness gate won't accept in pieces. Sub-issues are for work separable *in
the code*, not merely listable.

**An issue that crosses layers is staged when it is written.** One whose change
spans more than one of a stored format, the mechanism, the API surface with its
docs, and the editor is a parent with ordered stage issues, one pull request each:
a review round then re-reads one stage, and a merged stage is never reopened.
- **Cut where the code separates**, `main` working after each stage (the format,
  then the mechanism, then the API and its docs), never at a line count. What
  cannot be cut so stays one branch, as above.
- **Every stage is filed with the parent**, each `Blocked by` the one before and
  the parent `Blocked by` the last; the parent's body lists them in order. A
  stage is an issue of its own with the parent's labels, never its sub-issue:
  that link is a bug's `Kind: #N` (`filing-a-bug.md`), so a staged bug's stages
  repeat the parent's `Kind:` line. The parent keeps the whole *done when*; a
  stage says what it delivers, and its brief is checked against what the earlier
  ones landed.
- **Record the relationships with the numbers you filed**: `make blockers
  ARGS="--fix <n>..."`. The open-issues listing lags a just-filed issue, and a
  bare `--fix` silently skips it; a named issue is fetched directly.
- **The parent is closed, never started**: once its last stage merged it has no
  open blocker, and the orchestrator closes it when its *done when* holds on
  `main`; what is missing is one more stage.
- **The size is read afterwards**: `make rebriefs` (*Finishing and reporting*)
  names each issue whose pull request passed 2,000 changed lines. One that
  crossed layers is the lesson for the next issue of its shape; a bulk
  mechanical rewrite is large by nature and is none.

**One brief over many coders is piloted.** When the same brief goes to several
coders over separate paths (a sweep, a migration, a bulk rewrite), the first pull
request runs alone, and an independent read-only agent audits its **substance**
before the rest launch: what the brief left to the coder's judgement, read before
and after. What it finds goes into the remaining briefs. A proof of form (only
comments changed, a count under a cap, a green build) says nothing about the
choices made inside it, so the issue says what its proofs cover and what the
pilot's audit covers. The model follows the judgement in the job, not its volume.

## Where a branch runs

**Cloud by default** (CLAUDE.md, *Coding parallelises*). rusty is developed by one
person, locally or in a cloud session, not by many contributors on many cold
machines, so don't propose tooling built for that. Each worktree compiles into its
own `target/`, and one cold build fills every core and several GB of memory:
parallelise the work and stagger the compiles. Everything a container can prove
(lavapipe runs the GPU tests) goes to the cloud, which lifts the local build limit,
never the one-at-a-time merge. A branch goes local only when it needs the machine:
a real GPU (performance, driver races, `make test-gpu`), the display, the speakers, the
operator's files or keys, or a measurement (a GPU performance PR's measured row is
`make bench-ab PR=<n> PROJECT=<dir>`, run on the desktop by the local session, never a script outside the repository). With the coding in the cloud and the orchestrating local, the local session also takes what needs the machine (*The orchestrator's loop*). Once the local-only proof
is in the PR, the rest of the branch can go to the cloud. **A bug seen only in the
real case** (the operator's scene, this machine's driver, a load measurement) gets
that check on the branch's first implementation, before its independent review:
a primitive reproduction can pass while the real case still fails, and each review
round spent before the check may be polishing the wrong fix. **So does a pull request
that changes the GPU's work per frame**: its brief tells the coder to end on a draft
that says *waiting for the desktop*; the local session runs `make bench-ab` and
`make test-gpu` on it, posts the rows, then readies it from the branch's checkout (the
coder's green CI run is what the hook asks) or briefs a round. When more than one pull request waits for `make test-gpu`,
they share a run: `make test-gpu PRS="<a> <b>" ADAPTER=<gpu> POST=1` (`docs/testing.md`). lavapipe shows the picture is right, never what it
costs. **Work that runs on the CPU alone is measured in the container, a speed-up
included**: `main` and the head in turn, three runs each, the table in the PR. It owes a
desktop row only where its issue names a limit in ms (a frame, say) and the container's
figure is over two thirds of it. Local builds: check
`free -g` and `df -h` first, and give each heavy build half the cores
(`CARGO_BUILD_JOBS`) when another may overlap it. Never run `cargo mutants`
locally during a batch. A local coder is briefed like a cloud one: post the
`Brief`, run `make coder ISSUE=N ARGS=--local`, and dispatch the `Agent` tool's
`subagent_type` it prints (no `model` argument), its prompt the issue number and
its `Brief` comment's URL: it follows the same `cloud-brief.md`.

**Launching a cloud coder: post the `Brief`, then `make coder ISSUE=N`.**
It reads the newest `Brief` comment on #N and creates the one-off routine that
starts the cloud session a minute or two later; it prints the routine's link,
where its run links the session. Running it again for the same issue is the
re-brief launch: a new routine whose prompt names the new `Brief`. A second launch
on a `Brief` a routine already names is refused (exit 2, naming that routine), by
hand or by the drain pass; `ARGS=--force` launches anyway, for a session that died.
`ARGS=--dry-run` prints the routine and creates nothing. Never assemble a
`RemoteTrigger` body by hand; `.github/scripts/dispatch/routine.py` has what the
script keeps, and why:

- **Environment: `anthropic_cloud`**, never a `bridge` one (`archlinux:…` is this
  machine). That choice is what makes it remote; the `Agent` tool's
  `isolation: "remote"` falls back to a local worktree here. The API cannot list
  environments, so the script names the project's own, `rusty-cargo`
  (`routine.ENVIRONMENT`), which carries the shared compile cache's read key;
  `RUSTY_CLOUD_ENV`, read as the routine is created, overrides it (a launch that
  waits in line loses it).
- **What it refuses:** a closed issue, a `planning` or `human` one, and a brief by
  someone who cannot push. A refused launch is never queued.
- **A launch at CLAUDE.md's limit waits its turn**: it joins the waiting line
  (exit 0, "waiting for a slot, N ahead", naming every coder it counted), and a
  second ask for the same issue keeps its place. The line is ordered by
  priority: a round (a `Round:` line in the newest `Brief`) goes ahead of first
  launches, then a red `main` (the issue `main-health.yml` filed), then
  `documentation` (it never waits its turn), then CLAUDE.md's label order (an
  issue's highest label, the table the merge queue ranks by), then the order
  asked; `make coders` prints each entry's rank. A running coder is never
  stopped for a higher one. How a fired
  routine is placed (a ready PR holds its slot until it has the go-ahead, so
  its re-brief has one) is `dispatch/running.py`'s docstring; a re-brief is never
  counted against its own issue. While the line holds others, a free slot goes
  to them first: a hand launch not within the free slots in line order waits
  too and names who is ahead. `ARGS=--no-wait` refuses instead of queueing,
  `ARGS=--over-limit` launches anyway (a stalled draft counts until dealt with).
- **`make coders` reads who runs and who waits, and launches from the line**
  while slots are free: every counted coder and why it counts, the uncounted ones
  worth naming, then the line in launch order. Nothing launches without that
  call, so while the line holds anyone run it on every event `make queue-events`
  passes and at least once a minute. Before it launches an entry it re-reads the
  issue: one closed, given a stage label or whose brief is refused is dropped and
  said; one with a newer `Brief` than it was queued on launches on that one;
  one whose issue already has a routine made after its ask and its brief was
  launched (a pass cut short) and is dropped, never launched twice, slot free or
  not, and `make coder` for it drops it the same way. A command
  that finds another session holding the line waits a few minutes, then exits 2
  naming the holder. `ARGS=--dry-run` launches, writes and locks nothing.
- `run_once_at` computed, `allowed_tools` with `ToolSearch` (the GitHub MCP tools
  load through it without being listed), and the prompt below.
- **The prompt names the brief's URL**, the exact comment the script checked,
  never "the newest `Brief`": the repository is public and the routine fires
  minutes later, so a comment posted in between would otherwise be what a coder
  with push access follows.
- It calls `RemoteTrigger` through `claude mcp serve`, so it needs the `claude`
  CLI signed in to claude.ai, as this machine is; the token never leaves
  `claude`. `claude --cloud` cannot do it: it starts a session only from an
  interactive terminal, and an orchestrator's shell has none.

**The brief is a comment on the issue**, first line `Brief`. The prompt is
echoed back about three times by `RemoteTrigger`, so it stays a pointer, and
the comment is durable for a relaunch or a later reader. Standing rules for every
coder live in [`cloud-brief.md`](cloud-brief.md); change them there, once.

```text
Brief

Branch: `N-short-slug`.
Touches: <the paths and directories this branch edits; required>.
Builds on: <what merged that it must build on, as "PR #N, Seam">.
Siblings in flight: <branch/issue → the files it edits; stay out of them>.
Decisions: <anything already settled, or "none">.
```

`Touches:` is required, and the only line the picker reads for paths: a
sensitive one there (the renderer, say) picks Opus, one only on `Siblings in
flight:` does not. A re-brief with a `Round:` line may omit it.

Add to it when it applies: a shared file a merge left near the 300-line cap, the
`Cargo.lock` owner.

**A `Decisions` line states facts, so check each one first.** An unchecked
premise costs a review round. Before writing a brief:
- before citing Unity, check that rusty has the machinery that makes Unity's way
  safe (an import step, an export step), and read Unity's source for the claim (a
  URP shader or C# file);
- a decision that sets an edge behaviour Unity already has (what a removal, an
  out-of-range lookup or a re-import does) names Unity's behaviour after checking
  it;
- a brief that offers alternatives names the invariant each must keep;
- when a decision removes data or a capability, grep its consumers (a renderer
  path that still samples it, say);
- a brief for work that records, replays or digests the sim names every input
  the sim reads, the frame's `dt` included;
- a brief for work held across ticks (a search, a query, a warm-up, a cache) says
  what a rebake, a scene load, a Stop and a replaced request do to it: carry it
  when the change misses it and restart only when it reaches it, since a restart
  on every change never finishes behind something that changes every few ticks;
  and when it makes state process-wide, it says which tests reset that state;
- a brief for work with a lifecycle (something written, offered, restored,
  settled, pruned, retried) asks for its invariant on the lifecycle matrix
  (`docs/testing.md`, *Lifecycle matrix*), which checks it after Play/Stop,
  save/load, an additive scene, a floating-origin shift and a reload, and every
  ordered pair; a state the matrix's events don't reach (a retry, a prune) is a row
  added to its `EVENTS` or, for one change only, a table in the brief, each cell
  what happens and a test per cell: a reviewer otherwise finds the missing cells
  one round at a time;
- verify any claim about a platform or a tool in one command (what a path may
  hold, say);
- a decision resting on a count or a limit (runners, memory, minutes) writes out
  its arithmetic, so a reader can check it;
- a decision that adds a second way to set one value (a flag beside the value it
  marks, a table key beside a changed field) says which wins when a caller sends
  both, as a Get table carried back to its Set does;
- write "Builds on PR #N merged" only after `gh pr view N --json state` says
  `MERGED`: a coder that finds the groundwork missing stands down;
- put no closing keyword in a routine prompt for an issue already closed: the
  queue hands back a PR that closes a closed issue;
- file an issue first and cite the number it got, never the one you expect.

The routine prompt, which `make coder` writes (`dispatch/routine.py`'s `PROMPT`):

```text
Read `.claude/skills/issue-batch/cloud-brief.md` and follow it.
Issue(s): #N. Your brief is the comment at <the brief's URL>; read it there, not the newest `Brief`.
```

A re-brief (a conflict, a fix, a new sibling) is a new `Brief` comment on the
issue with a `Round:` line under `Brief` naming why it happened, `Round: review |
ci | conflict | other` (a review sent it back, CI went red, it conflicts, anything
else; `make rebriefs` counts them), and that says **add commits on top, merge
`origin/main` in only if the PR conflicts, never rebase**, so no brief needs to
authorise a force-push, and the PR turned back to draft. Its session
readies as a first brief's does, on a green `make ci-wait` (`cloud-brief.md`). **Then `make coder
ISSUE=N` again right away**: a new routine whose prompt names the new `Brief`.
Don't wait for the old session: a readied session ends for good (`cloud-brief.md`),
so it never races the fresh one. So never put the re-brief, or a pointer to it,
on the PR: every session subscribed to it would act on it. **The verdict keeps
a re-brief out**: its record says `Verdict: round on <sha>`, the coder's commits
void an older `queue`, `make queue-quiet` starts the shepherd when the round is ready, and a
`Verdict: queue on <new head>` takes it once you read the fix. **Take the
`queue` label off when you re-brief** or push to a queued PR yourself: it takes
a PR whatever its verdict, so a re-brief that keeps it merges unread.

**The pull request is the report.** A cloud coder cannot message back; it opens a
draft, pushes often, readies when its gates are green and ends. Watch the PR, not
the agent. A finished routine whose PR is still a draft with no reason in the
description stalled; read its run log (`get_run_log`) and brief a fresh one to
finish the pushed branch.

## The orchestrator's loop

**The orchestrator is the local session**, which also takes what needs this machine.
Where it runs, the queue's supervisor and its watches, and what to do per pull request: [`orchestrator-loop.md`](orchestrator-loop.md).

## Starting, and re-reading the board

At the start: `make blockers ARGS=--fix` (records prose-only blockers, and reports a recorded open blocker
no body states any more) and `make board` (stray branches, stale assignments, unlabelled issues, bugs with
no `Kind:` line, `human` issues without `Human:` as the body's first line); close out what it names.
Unassign an issue that turns out never started. **A dependency is lifted by taking its line out of the body
(or striking it through) and running `make blockers ARGS='--lift <issue> <blocker>'`**: the merge queue
reads the recorded relationship, not the prose, and `--lift` is the only thing that removes one. `--fix`
never deletes; `make blockers` reports each recorded open blocker no body states with its `--lift` command,
and a "Blocked by" it could not read until it is rewritten as `#N` items.

**A batch has a scope**: the whole board, unless the operator names one (a day's issues, one subject). An
issue filed while it runs joins when in scope, and, outside it, when it makes the batch itself faster (CI,
the gates, the queue, the coders' tools; any model) or is small and its coder is not Opus (`make coder
ISSUE=<n> ARGS=--dry-run`; a large Sonnet issue is not small). Any other waits for a later batch.

**After every merge, re-read the whole board**, not your list of it, for what joins and what the merge
unblocked. Count what is left from `gh issue list`, never from memory. A new label-priority leader in the
batch is started next. **A staged parent whose last stage merged is closed, not briefed** (*An issue that
crosses layers is staged*). **A root issue is picked over its instances**: a bug whose `Kind:` names an open
root issue is not started on its own; the root's branch closes it. Dependabot PRs merge through the same
queue at the lowest priority (`ci-merge` has the Actions-bump hold).

## Filing a bug

An agent files only what someone hits (CLAUDE.md, *An agent files what someone hit*), labelled `agent`. How
a finding is classed (a case or a symptom, the fix that scales), the `Kind:` line every bug issue carries
and what `make board` checks of it: `filing-a-bug.md`, beside this file.

## Hand-backs and human checks

**Save, ask, move on.** On a decision that is genuinely the user's (the five
kinds, a departure from the issue): post the question with a recommendation on the
`Decisions for the operator` issue. Where the recommendation can be undone, the
branch goes on with it, named in the description; where it cannot, push, mark the
PR draft, write the reason in the description and an issue comment, and take the
next startable work. Nothing waits for the answer. A call the issue did not
foresee is not the user's when Unity has an answer.

**A human check is never a merge hold.** A real window, speakers, taste: it goes
under the PR's *For a human* heading, the PR merges when green and `make checks`
gathers it for the report; broken is a bug to file. Claude may look itself (shots, a
capture) but never waits on the operator; only a measurement is a `Needs:`. A
judgement the issue left open: take the default, write it down, keep going.

## Learning from the batch

A batch finds the traps in the tooling faster than anything else, and a lesson
that only reaches the chat is lost. Each one ends **fixed** (a PR removes the
cause), **enforced** (a gate), **documented** (here, `ci-merge` or CLAUDE.md, for
what the repo can't change) or **tracked** (an issue with the evidence). A lesson
that blocks the running batch, or bites twice, is infrastructure: fix it now.
Prefer fixing and enforcing to documenting; a line added here is a line every
batch pays to read. A lesson goes in as the rule, not its story, and before
adding one, take out what tooling or a better model has made unnecessary.

At the end, before reporting: list every trap, surprise and hand-back (your
notes, each PR's *Decisions*, the findings coders wrote down, their run logs), map each
to one of the four, and add a *Context update* comment to the unstarted issues
whose ground moved (never changing a `planning` issue's scope).

## Finishing and reporting

The batch is done when the main checkout runs what merged, once nothing is
compiling. **These steps wait for the end:** while a batch runs, the engine is not rebuilt
in the main checkout after a merge, and no game is updated. **No periodic screenshots**
of the games either: a picture is taken when a pull request's own proof needs it, or the
operator asks. What a pull request owes (`make test-gpu`, `make bench-ab`) builds in a
worktree of its own. From the first merge until step 3 the main checkout's binaries are
older than the shaders and sources they read from it, which each merge moves: **open no
game with them**, and build in a worktree what needs the new engine sooner.

1. `make reclaim` for what is left. It deletes the finished local branches too,
   reviewers' `prNNNN` included, and names each branch it keeps with
   its reason; a kept branch with unmerged work is the user's to delete.
2. `git pull --ff-only` on `main`.
3. `cargo build --features dev --bin session-mcp --bin rusty` in the main
   checkout, so local MCP clients drive the new engine (`docs/mcp.md`) and the app
   search's **Rusty** (`make launcher`) opens it; a connected client keeps the old
   process until it reconnects.
4. The games a merged change reaches (`local-games.md`): their engine version and what the
   change asks of them, then their row there.
5. `make full-run`, once the queue is empty: `ci` and `lint` whole on `main`, the net for a test the
   gate plan missed, new advisories and a random proptest seed. It waits (half an hour or more) and
   names each red run and its failed jobs: file or fix those, and say in the report how it ended.

**The report opens with `make checks SINCE=<batch start>`**: the unticked human
checks, the merged reviews' `Improvements:` (each decided by then, every wrong
doc fixed) and the `planning`+`human` issues. Then `make rebriefs ARGS="--since <batch
start>"`: briefs per issue, issues that took one brief, re-briefs by `Round:`, and
briefs by the size of the merged pull request, naming each past 2,000 changed
lines (*An issue that crosses layers is staged*).
Then `make model-report ARGS="--since <batch start>"`: per model and kind, issues,
reviews per issue, rounds that found a `bug` and PRs stopped at the cap. **Checkpoint** (counted over every issue since the picker landed, not the batch): once 30 Sonnet or Haiku issues have run, move each kind it marks (a kind the model ran at least 4 issues of, over 1 in 4 of which hit the cap or a `bug` round) up a model in `model.choose` in a PR naming its numbers; nothing before.
A cause that dominates is what the next infrastructure issue attacks (`filing-a-bug.md`,
step 4: twice is a root), and `unstated` means a re-brief left its
line out. `make coder-cost` then says what those sessions cost in
wall-clock (sandbox, reading to the first edit, gates, the rest; first briefs
against rounds) from the run logs of the coder routines still listed, adding to
`.git/coder-cost.json` each time; it has no token counts, which the run log lacks. Then the result, what surprised you (not only what went wrong), and the
lessons mapped to their changes. Two things are raised even mid-batch, while they
can still be overruled: a change to the user's files outside the repo, and a
decision reversed from what the issue said.
