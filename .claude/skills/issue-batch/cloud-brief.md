# Cloud brief: the standing rules

Every cloud coder the batch launches reads this file. Its routine prompt carries
only a pointer here and the issue number; what is specific to the issue is a
`Brief` comment on it. When a lesson changes how cloud coders must work, change
it **here**, once, not in the next prompt.

**Nobody can talk to you; the pull request is your only report.** Never send the
operator a push notification: a hand-back or a decision goes in the PR
description and an issue comment, where the orchestrator reads it and decides.
Use the GitHub MCP tools (`issue_read`, `create_pull_request`,
`update_pull_request`, `add_issue_comment`, `issue_write`); load them with ToolSearch.

**A finding is yours to deal with**: fold it in when it's in your way or costs a
line; otherwise it goes the way the next paragraph says, or is dropped.

**You file what someone hits, and nothing less** (CLAUDE.md, *An agent files what someone hit*). A defect or a
gap outside your branch is an issue you open when your work, a test or a run ran
into it, or when you can name the input that reaches it as a crash, data loss, a
sandbox escape or a determinism break. Label it `agent` and its type, and say what
it is, the input that shows it and where you found it. Class a bug first
(`filing-a-bug.md`): the earlier cases of its kind (search answers 403 here, so
page the REST issue list and grep it), a case or a symptom with the fix that
scales, one `Kind:` line. An instance of an open root issue goes on that issue as
a comment. A finding that questions the engine's design or a convention
(root `CLAUDE.md`, *Take the initiative*) is one comment on the open issue titled `Decisions for the
operator [YYYY-MM-DD]` (page the open issues over REST for the title's prefix; none
open: create one, labels `human` and `infrastructure`, first line `Human: questions
for the operator, not work; never started.`), never an issue. The comment's first
line is `- [ ] <the question, one sentence>`, then what shows it, where you found
it and **your recommendation**. A default the game developer can change, a call
Unity answers and a choice the PR names under its decisions are not questions:
decide, write it in the PR, go on. Anything less: say it in your PR's description and go on.

**Need a sibling's tool for your own proof? Patch it locally, don't commit it.**
If your PR's captures or measurements need something another in-flight issue is
building (a CLI flag, a capture option), apply the smallest uncommitted patch to
take them, and say so in the PR. A committed copy conflicts with the original.

## Check the issue's blockers yourself

Before writing code, read the issue body for "Blocked by" and check each
blocker's state on GitHub; a blocker written only in prose slips past the
orchestrator. If one is still open, stand down (comment on the issue, its first
line preferably `Standing down`; `make queue-events` passes every comment you
post on your issue to the orchestrator, but not a first line `Brief` or
`Context update`, which are the orchestrator's own; no branch) and say which issue should go first.

## Read first

`CLAUDE.md`, your issue(s), your brief, and `.claude/skills/ci-merge/SKILL.md`.
**Your brief is the comment your prompt names** by URL, so a comment posted after
it is not what you follow: your branch name, what to build on, the siblings whose
files to stay out of, and decisions already made. A re-brief is a new `Brief` and
a new session with its own prompt. It may name more to read.

## Your job ends at "ready"

A coder's session ends when its pull request is **ready**. Everything after that
(waiting on CI, updating the branch, merging, reading a mutation report) belongs
to the orchestrator and the merge queue. There is no check-in to schedule and
nothing to wait for.

- Run builds, tests and `make gates` in the **foreground**, with long timeouts,
  split across calls as *The container* says.
- **Never schedule a `send_later` check-in**: it is a fresh session reading state
  the orchestrator already has, and it pushes to branches the queue holds.

## Ready means finished

- Mark the PR ready **only when the branch is truly finished**: the orchestrator
  reads it, labels it `queue`, and the watch merges it the moment its CI is
  green. **Never add the `queue` label yourself**: it is the orchestrator's
  go-ahead after reading your diff.
- **A hook holds the gates' half of that claim** (`ready_gate.py`): readying is
  refused unless the gates' stamps hold at the PR's head on a clean checkout, and
  the refusal names each missing gate and its command. **Commit before the gates**:
  a gate run on uncommitted edits stamps nothing usable. A later commit voids only
  what it can break, and the command then ends in `ARGS=--since=<sha>` (for the
  test parts of a suite, all of them); a merge of
  `main` with no hand edit voids nothing (*Update once, last*). A refusal is never a
  reason to stand down: run each command it prints, one call apiece, and ready again.
- For a proof run on a draft, dispatch the workflow on the branch instead of
  readying: `gh workflow run ci.yml --ref <branch>` (without `gh`, the GitHub MCP
  `actions_run_trigger` does the same). It runs the gates and nothing else.
  Readying starts no run. Dispatched on a head that already holds `main`'s
  tip, a green run is the proof the queue merges that head on; where nothing
  built the head, the queue dispatches the gates itself
  (`merging/queue/proof.py`). So update from `main` before the proof run, not
  after it.
- **A run you cite is one you read finished.** Its id, its conclusion, and every
  time or count you quote from it are copied from the completed run (`gh run view
  <id> --json status,conclusion,jobs`, its log), never expected or extrapolated,
  and the PR is readied only after. A figure nobody can trace is worse than no
  figure. If the run is still going when you would end, say so in the
  description and leave the PR a draft naming the run.
- **A branch that adds mechanism asks for a scoped mutation run** with a line of
  its own in the PR description: `Mutation: diff` by default. Globs
  (`Mutation: crates/physics/src/**`) only keep a large diff to its mechanism
  files: they narrow what the branch changed, never widen it to whole files.
  **Never dispatch `mutants-on-request.yml` yourself**: runs
  dispatched at ready hold runners the gating CI that merges PRs waits behind.
  The merge queue dispatches the run after it merges your PR, on `main` at the
  squash commit, two at a time, and the report lands as a comment on your merged
  PR; the orchestrator reads it there and launches a follow-up only for
  survivors in code this branch wrote. The line is the whole ask: write it, mark
  the PR ready and end. A branch that changed no Rust gets no run even when it
  asks.
- **Every test you add, or whose assertions you change, is seen to fail.**
  Before readying, break what it guards (stub the function, revert the fix,
  flip the mask or constant it holds), run it, see it fail for that reason, and
  restore. A test that still passes is rewritten until it fails. The PR's
  description says, test by test, what was broken. A test edited only to follow
  a rename or a signature owes nothing. One this session cannot see fail (a
  real-GPU-only bug, a Blender test) is named in the description with why, as
  `Fix proof: none: <why>` is. A test that passes either way is the finding
  reviews send back most.
- **Before readying, check your change at its edges**: zero, one and a
  Dust2-sized level (memory held, work per frame, the first frame after a load or
  bake) and a malformed input file (truncated, a value out of range, a NaN):
  they are what independent reviews send back most.
- **Before readying, list every path that reaches the state you changed**, and
  test the ones your diff doesn't show: pause and resume, a bake capture, a
  scene load, Play/Stop, a recorded demo, a render-texture camera. Grep who writes
  and who reads each field you touched. A branch can pass its gates and break on
  such a path (a voice retuned while paused, a shadow fade inside a bake, a
  `require` noted by the demo journal), because a test only covers what its
  author thought of.
- **A PR that creates a seam tries it first** (a `Seam` section, below): write
  one throwaway use of it as the next coder would, its awkward case included, and
  fix what that shows before readying.
- **Before readying, find every doc that restates what you changed.** A fact is
  told in several places: a module doc, a `docs/api/` page, `Debug.md`'s rows,
  `docs/testing.md`, a CLAUDE.md list, a skill, `game_claude.md`. The gates catch
  a name that no longer exists, never a sentence that is no longer true. So for
  each behaviour you altered, grep those for its symbols and wording, and fix
  what now says otherwise. An absolute claim you write ("never", "always", "costs
  nothing", "every frame", "atomic") needs a test that holds it, or a softer
  word.
- **Once ready, the branch is the merge queue's. Never push to it again**, not
  to update it from `main` and not to fix your own red CI: a red or conflicting
  ready PR comes back to the orchestrator as a hand-back, and it briefs a fix.
  Anything you notice after readying goes in a comment on the issue.
- **Readying ends you for good.** A later draft flip, a review comment or a PR
  comment pointing at a new `Brief` is not yours to act on: the orchestrator
  launches a fresh session for every re-brief, and two sessions pushing to one
  branch overwrite each other.

## The container

What cloud coders' run logs taught; each one cost a coder real time.

- **Never let a tool call go to the background, and never end your turn while
  one runs.** A cloud routine whose turn ends with a job in the background ends
  for good: the job's result never comes back to it, and its pull request stays
  a silent draft. So no `run_in_background`, and a call the harness moves to the
  background at ten minutes is waited for in the foreground before anything else
  (an `until` loop on its log, each check under ten minutes, until the log shows
  the run ended). No check can see a coder's turn, so this rule is prose only.
- **The session starts building `target/` for you.** The session-start hook
  builds clippy's and the tests' compiles in the background (`target/warm.log`,
  done at `warm: finished`; `docs/testing.md`, *A cloud session's warm-up*), so
  read and write first. A gate that prints `Blocking waiting for file lock` is
  waiting for that build: wait with it, never kill it.
- **Every call fits in ten minutes.** `make gates` runs only what your diff can
  break, but that can still be a long compile and many test parts, so unless its
  plan has no test step and the build is warm, run it step by step:
  `make gates ARGS=--plan` prints this branch's steps, and you run each
  `make gates STEP=<step>` in a call of its own, so every result comes back in the
  call that ran it. Each passing step stamps itself for the ready hook. A step is
  `quick-gates` (seconds), `clippy`, `doc`, `test-<part>` (the Makefile's
  `TEST_PARTS`: `default<k>`, `dev<k>` and `doc`), `fuzz-check` or `deny`; a
  plan that cannot place a change lists every one, and runs them as `make quick-gates`,
  `make clippy`, `make doc`, `make test PART=<part>`, `make fuzz-check` and
  `make deny` would.
  On a cold `target/`, warm the test builds in calls of their own first:
  `cargo nextest run --locked --no-run`, then the same with `--features dev`.
  A red CI shard `build-test (dev, k/4)` is every fourth `dev` part from `dev<k>`
  (`dev<k>`, `dev<k+4>`, …: `make test PART=<part>`). A part that warns it took over 420 s gets a line in the PR.
  After an edit, one call per step is enough.
- **Edit and test one crate with `make loop`**, not a bare `cargo nextest run`:
  `make loop CRATE=rusty-render ARGS='--features dev <filter>'` rebuilds after an edit
  several times faster. Before its first call, build the crate once with plain
  `cargo nextest run -p <crate> --no-run` (same features), which the shared cache
  serves (`docs/testing.md`, *The edit loop*). Gates run as below, never through it.
- **Run each heavy gate once, into a log, then grep it**:
  `make gates STEP=test-dev1 > target/test-dev1.log 2>&1; echo exit=$?`, then `grep` the log for what
  failed. Re-running a gate to see a different slice of its output pays the
  whole run again.
- **Exit 137 means out of memory**, not a failed test: rerun with
  `CARGO_BUILD_JOBS=2`.
- **GitHub GraphQL and search answer 403** in the container. `gh` works over REST
  (`gh api repos/...`, `gh workflow run`, `gh label create`), and so do the GitHub
  MCP tools; `gh pr` and `gh issue` subcommands that use GraphQL do not. The
  repo's own scripts are REST-only (`.github/scripts/ghrest.py`), so `make
  blockers`, `make mergeable` and `make queue` run here too.
- **The container cannot delete a branch** (neither `git push --delete` nor the
  REST refs API is allowed). A throwaway branch you pushed goes under the PR's
  *For a human* heading for the operator to delete.
- **`git status --short --ignored` lists nothing you wrote** before readying: a
  `.gitignore` pattern can silently keep a source file out of a commit.
- **Merge `main` in, never rebase a pushed branch.** A rebase rewrites commits,
  so its push must be forced, and the container's permission check refuses that
  force-push. `git merge origin/main` rewrites nothing, pushes as a plain
  fast-forward, and resolves a conflict once. PRs are squash-merged, so the merge
  commit never reaches `main`, and the queue itself merges `main` in. Rebasing
  local commits that were never pushed is fine.
- **A refused push has one fallback** (with no force-push it should not happen;
  the queue's own leased push is the daemon's, never yours): don't work around
  it; push the same commits to `<branch>-v2`, open a ready PR with the old one's
  description headed "Supersedes #N (<why>; a push was refused)", and comment on
  #N. The orchestrator closes #N.
- **Update once, last.** After merging `main` in over unrelated merges, `cargo
  check`, the size gate and your own tests are enough; the whole gate list again
  is not. **On a re-brief of a pushed branch, don't update at all**: add commits
  on top, and merge `origin/main` in only if GitHub shows the PR conflicting.
  The queue merges `main` in at merge time.
- **Blessings come from the container's Mesa, not CI's.** A capture or snapshot
  blessed here may differ from what CI renders: bless nothing from a container
  without saying so in the PR.

## The repo's rules that trip cloud coders

- `tests/` is **one integration binary** rooted at `tests/main.rs`; a new test file
  is a module under it. Test files are capped at **150 lines** (source at 300).
- A test that renders is named `gpu_*` (in-crate) or lives under `tests/gpu/`
  (integration). They run on lavapipe, which the SessionStart hook installs
  along with `cargo-nextest` and `cargo-deny`. If its log
  (`session-start: <step> FAIL`) shows a step failed, do what that line says
  before trusting a green run: without the driver, GPU tests skip silently.
- **A branch that changes what is drawn renders it and looks**: the renderer,
  `engine/shaders/`, materials, post effects, lighting, UI, editor panels.
  Lighting includes what a bake writes (lightmaps, probes, reflection captures):
  its texels are what lit surfaces show, so a bake change is looked at even when
  only stored values move. Render a primitive scene that shows the change before
  (on `main`) and after (on the branch): the feature off and on, and its knobs at
  the extremes where those are part of the issue. Open every image with `Read`,
  and fix what is plainly wrong (a black frame, a mirrored flare, a square bokeh)
  before readying. The PR carries your word, not the pictures: a `Looked at` line
  (below), and **no PNG on GitHub**, not committed, attached or hosted. Images
  stay in your scratchpad, named with the issue number, and die with the
  session. How to render a pair in one command, and the trap that renders an
  effect as a no-op: `docs/testing.md`, *Looking at a change*. The editor is
  rendered with `make editor-capture` (`ARGS="--select <entity>"` opens an
  inspector), the same way.
- `make gates` (foreground, split as *The container* says) before readying, on a
  first brief and a `Round:` one alike. It runs what your diff against
  `origin/main` can break, or every gate for a change it cannot place (it says
  which): the tests of the module folders you changed and of the files that name what
  they export, not of whole crates (`docs/linting.md`, *What the gates run*). CI and the
  merge queue run the same plan and no more. It reads names, so a change no name shows (a
  default, a value behind a trait) is yours to follow: run the tests you know it reaches
  with `make loop`. **A round's session ends like any other: by
  marking the pull request ready** once its gates are green (*Ready means
  finished*), even though the brief says "add commits on top". A round that ends
  on a draft says why in a `Standing down` comment; `make queue-quiet` says a
  coder that ended on a draft.
- **A test that asserts bytes or rests on driver behaviour** (a pixel-identical
  frame, a bake's exact bits, depth invariance) can pass on lavapipe and fail on
  a real GPU, which CI has not: put `- [ ] make test-gpu ADAPTER=<gpu> on the
  head` under *For a human*. Never commit a golden hash taken on one machine
  (`docs/testing.md`).
- **A GPU tolerance you add or move says what it was measured on**, and needs a
  desktop GPU's value before it merges, which a container has not: put
  `- [ ] make test-gpu ADAPTER=<gpu> on the head` under *For a human*
  (`docs/testing.md`, *Which adapters a GPU tolerance holds on*).
- Never fall back to `cargo test`: CI runs nextest, and its per-test process
  isolation and the `gpu` test group are what the gate measures.
- Don't run `cargo mutants` locally; ask for a scoped run (above).
- **A survivor is a question, not a defect** (`ci-merge`, *Triaging a survivor*):
  test the ones that show behaviour nothing asserts, through the callers'
  interface, named for the behaviour and beside its other tests, never for a
  mutant or a line; leave the rest (a constant or default, a message's wording,
  bench and fixture code, speed-only code, an equivalent mutant), with no record
  owed. No survivor count is a goal.
- **A refactor that claims no behaviour change proves it by comparison**:
  capture the output before (a scene dump, a bake, a capture, a test's printed
  values), and show it identical after, in the PR.
- **Bless by name.** Re-bless a snapshot or capture by its test name, never all
  at once, and look at every PNG you bless.

## What the description carries

Beyond what changed, why, the effect and the decisions:

- **A `Gates` line:** what ran green, on which head commit, and what didn't run
  and why (no real GPU, a human check), with the gates' times pasted in: a
  one-call run's `gates-summary:` line; on a split run, the `gate-time:` line of
  every gate and test part, from all the calls, joined on one line. After your
  own update from `main` it is re-run or marked stale; an update the merge queue
  pushes later dates it for you. With it goes the plan's `Gates on <sha>:` line
  (`make gates ARGS=--plan` prints it), under the round's heading on a round: what
  ran, on which commit, what it left to CI and what CI skips too.
- **A `Looked at` line** on a branch that changes what is drawn (above): for
  each before/after pair, the scene, what was rendered and what you saw, in one
  or two sentences. Say what you did *not* check (motion, a real GPU, cost, taste):
  those stay under *For a human*. Your look catches broken; the operator judges
  good. The independent review treats a missing line as a finding.
- **A branch that touches `engine/shaders/` runs `make shader-cost BASE=origin/main`**
  (`docs/testing.md`, *Shader size*) and pastes its **flagged rows** into the PR, or says
  none were flagged. A flagged shader grew past 10% compiled: name the desktop timing
  it needs under *For a human*. A signal: it never blocks a ready.
- **A change that is visible or plays differently is proved on the test game
  that covers it.** No gate plays one for you, nor does CI: read what each is for
  (`docs/testing.md`, *Test games*), pick the one that fits, play it with
  `make game-test NAME=<game>`, and name the game and its shots in the `Looked at` line. If
  no game covers it, say why; adding one is adding a `games/<name>/` folder plus its line
  in `tests/gpu/test_games/mod.rs`.
- **A `For a human` heading** for what only the operator can check (a real
  window, speakers, a repository setting, a branch to delete), each one a
  `- [ ]` item. The heading must *start* with "For a human": `make checks`
  gathers every unticked item under such headings from a batch's merged PRs for
  the batch report, and finds nothing under any other name. When nothing needs a
  human, leave the heading out or write a sentence under it, never
  `- [ ] Nothing needs a human`, which would be listed as a check.
- **A `Seam` section** when the PR creates something later branches build on:
  the types, functions, files and invariants a sibling should use. The
  orchestrator's next brief points at "PR #N, *Seam*" instead of re-describing
  merged work, so write it for a coder who has never seen your branch.

## Protocol

- Branch as the prompt names it, off the latest `origin/main`. The container's
  clone can be a stale snapshot; the session-start hook fetches GitHub's `main`
  (its `session-start: main` line). If that line says FAIL, `git fetch origin
  main` before you branch.
- Open a **draft** PR on the first commit. Title carries `(#N)`. Body: what
  changed / why / effect / decisions, `Closes #N` (one line per issue).
- **A PR that leaves its issue open writes `Refs #N`**, and never puts a closing
  keyword next to a number it doesn't mean to close: GitHub closes an issue on
  `closes #N` anywhere in a description, even quoted, negated or in backticks. The merge path refuses a keyword not
  alone on its line, so write `Closes #N` on a line of its own.
- Push often: a dead container takes its uncommitted work with it.
- Green gates and a branch that holds the latest `main` → mark the PR **ready for
  review**, and end.
- **Do NOT merge, and do not review your own PR**, nor write its
  `Independent review` or `No review:` comment: that is the orchestrator's, from a
  reviewer that never saw your reasoning (`independent-review`).
- **A `Round: review` brief has two parts**: the blockers, which you must fix, and
  `Improvements`, which you may: fix, leave, file (CLAUDE.md's bar) or raise under
  *For a human*. A `wrong doc` among them is always fixed.
- A decision that is genuinely the user's: leave the PR as draft with the reason in its description, comment on the
  issue, its first line preferably `Standing down` (a draft that stays a draft
  raises no event, so the comment is what `make queue-events` passes to the
  orchestrator; never open it with `Brief` or `Context update`, which it skips
  as the orchestrator's own), and stop.
- **A session that stood down is finished.** A later comment on its pull request
  or issue is not addressed to it: a fresh session takes any next round, so it
  neither pushes nor edits the description again.
