# The orchestrator's loop

What the orchestrator does, wherever it runs; `SKILL.md` keeps the batch's other
steps (how many coders, what runs together, where a branch runs).

## Where it runs

On this machine, in the local session: it orchestrates, and it also does what needs
the machine: GPU checks on the real adapter, benches (`make bench-ab`, `make
bench-scenes`), bakes of the operator's scenes, a look in a real window. Its work is
found where the board leaves it: `Needs:` lines without a `Done:`, the unticked items
`make checks` gathers, and comments on the issues.

One orchestrator at a time: `make queue-daemon` keeps a second supervisor out on this
machine (its file lock). The cap on cloud coders is the local file
`dispatch/cap.py` reads (`make coders ARGS='--cap N'`).

The orchestrator writes no code: not a feature, not a fix
a review asked for, not a conflict's resolution. It picks work, writes issues
and briefs, reads diffs and labels; the one branch it writes itself is a small
documentation or doctrine PR (a skill, a `CLAUDE.md`, an agent definition).
GitHub is the batch's state: open PRs,
their comments and the routines and sessions lists resume a batch from
nothing, so nothing lives only in the scratchpad.

## The queue on this machine

**Start the queue once a draft exists, under its supervisor**:
`make queue-daemon ARGS="--no-check --since <batch start>"`, from a worktree under
`.claude/worktrees/` (`merge-queue`); from the main working tree it refuses and
prints the command to run instead. `--no-check` keeps the engine build off this
machine: no updated head or train tree is compiled before CI judges it, only
`tools/lint`'s build-free passes run (`ci-merge`, step 2), so merging costs `git`,
GitHub calls and a small lint build. Prefer it whenever the machine has other
work; the price is that an update broken by a merge ahead (rare) is caught by CI
a round later, not before the push. It detaches (a background command dies at two
hours), logs to `.git/merge-queue/queue.log`, moves its worktree to `origin/main`
before each watch, and restarts the watch by itself on every planned exit (the
deadline, "nothing left", a hand-back, `relaunch:`, the machine or GitHub failing,
with a backoff, five times in a row at most). It locks its worktree so `make
reclaim` leaves it alone; a lock left by a dead supervisor shows in `reclaim` as
stale, with its PID. `make queue-daemon` prints "supervisor started" only once
the child was seen holding its lock; otherwise it prints the log's last lines and
exits non-zero, or says *unconfirmed*. Its exit statuses are in `ci-merge`.

- **Watch it with `make queue-quiet`**, the one `Monitor` command, never a
  hand-typed `tail | grep` or a loop of your own. It follows the log
  `make queue-events` does (below) and handles a batch's routine itself: whenever
  a merge lands it fast-forwards the main checkout to `origin/main` (only on
  `main`, only forward) and runs `make reclaim`; once a minute it runs the drain
  pass (`make coders`; `ARGS=--no-drain` leaves that to you). It starts the
  **shepherd** (`make shepherd PR=N`, below) on a ready PR with no review
  decision or past its verdict's head, and relaunches the coder of a draft
  whose newest record is a `round` on its head, both found on every poll from
  GitHub alone, so what happened while the watch was down is acted on once it
  is back; each is kept by head or record in `quiet.json`, done once. It says only what someone must act on, each line beginning
  `QUIET:` or as the log said it: a shepherd's `round` sent or `hold` and why
  (never a `queue`), a shepherd that could not start, a PR reviewed with
  nothing that queues it or owing a `Needs:`, a coder that ended on a draft (below); with `ARGS=--no-shepherd`, a PR
  ready with no review decision or past its verdict's head, once per head; a hand-back, a
  stop, a new `bug`, a red `main`, a coder's comment (the full list:
  `merging/view/quiet.py`). A merge, a draft opening and a PR closing say nothing; it exits 1
  when the supervisor is not running.
  **`QUIET: #N: its coder ended and the pull request is still a draft: <why>`**
  is a coder that is not coming back (its run reads idle): read the description
  and the issue's comments, answer what it waits for in a new `Brief` and
  relaunch (`make coder ISSUE=M`), or run `make gates` and ready it if nothing
  is missing. It is said once per head and launch, and `make coders` names that
  coder as waiting; it keeps its slot. **A limit:** a shepherd that ends with no record is not
  started again on that head, and nothing is said: run `make shepherd PR=N`, or review by hand.
  `make queue-events` is the unhandled stream,
  for reading the whole board: it replays the log from 30 lines back (a re-arm from
  the end drops what the log said while no `Monitor` ran), passes hand-backs,
  merges, the supervisor's and the watch's stops, a held Dependabot PR, every PR
  turning ready, going back to draft or closing (one that turned ready or closed
  between two watches is said by the next, once; with no kept board, each ready,
  unlabelled one is said `is ready and unqueued`), and every comment a coder
  posts on its open briefed issue (`STANDING DOWN #N` for a stand-down, `COMMENT
  #N` for any other wording; `Brief`s and comments opening `Context update` are
  skipped as yours, so head a note of your own `Context update`, never `Brief`,
  which the dispatch tooling would read as a re-brief), and **exits 1 when the supervisor is not
  running**, so a dead queue is an event. Put the `Monitor` on it, never on the
  watch itself (a `Monitor` dies at 30 minutes and takes its command with it);
  re-arm it the same way.
- **Ask `make queue-status` whether the queue runs** (at a batch start, a resume,
  after a reboot): it checks the supervisor's lock PID alive (exit 0 running, 1
  not), prints the log's last line and its age, and a `STRANDED #N` line for each
  ready, labelled pull request passed over for over an hour on a green head.
  Never `pgrep -f`: it matches the checking shell's own command line.
- **Stop it with `make queue-stop`**, between pull requests; never by pattern:
  `pkill -f` kills scorsese's watch too, and a pattern your own command line
  contains kills the shell running it.
- Run bare (`make queue ARGS="--watch --no-check --for 70"` in the background),
  the watch needs relaunching by hand on each exit: its last line is `watch:
  resume: <command>`.

`ci-merge` has everything else about the queue.

Per pull request:

0. **The shepherd runs the review loop**, not you: a cloud routine on
   Opus (`.claude/agents/shepherd.md`, its steps in
   `independent-review/shepherd.md`), one fresh session per turn, started by
   `make queue-quiet` or by hand with `make shepherd PR=N`. It reviews (or
   writes `No review: <why>`), posts the record and its verdict, writes a
   round's `Brief` and flips the PR to draft; the watch relaunches the coder.
   It sends you, word for word under a `hold`, what it may not decide. Keep
   the batch's notes a review needs in `independent-review/notes.md`. The
   steps below are yours when you run the loop by hand (`--no-shepherd`), and
   for every PR the go-ahead's overrides stay yours: the `queue` and `hold`
   labels and `Needs:`.
1. **Read the description and the diff, then give the go-ahead**: the review
   record's `Verdict: queue on <sha>` line takes it into the queue with no
   label (`ci-merge`, *The merge, one tested tree at a time*); add the `queue`
   label only to override a verdict, and `hold` to keep a PR out whatever it
   says. `hold` also stops its review and blocks `make shepherd`
   for the busy window, so to wait on a desktop measurement put a `Needs:` line
   in the record instead; a later comment by someone who can push, its line
   `Done: <the same words>`, lifts it (an edit to the description does not). Check its decisions against the issue. Engine mechanism, a stored format,
   determinism, CI or the merge path, an agent doc (`CLAUDE.md`, a skill, a
   subagent definition), or a refactor gets the
   `independent-review` skill first; any other code PR gets a `No review: <why>`
   comment (`independent-review`, *Answering the findings*, step 2, says which
   PRs need neither), each with its `Verdict:` line; the queue hands back a PR
   without its record. What makes it a no goes back to the coder under a
   `Verdict: round on <sha>`; `hold` pulls a PR out of line. Its "follow-up" notes
   are filed only as the root `CLAUDE.md` allows (*An agent files what someone hit*): folded into a round, an
   `agent` issue for a problem someone hits, a comment on the open `Decisions for the
   operator [date]` issue for a question about a decision (`cloud-brief.md`), or dropped.
   The session that carries out an answer says so under the comment and, once every
   question is answered, closes the issue. If it asked for a scoped
   mutation run (a `Mutation:` line, which the queue dispatches after the merge),
   read the report when it lands on the merged PR (`ci-merge`, *Triaging a
   survivor*): each survivor is a question, so a follow-up names only the ones
   that show behaviour nothing asserts, and leaves the rest; no brief asks for
   zero survivors.
2. **A hand-back** skips that PR and the watch carries on. A mechanical fix (a
   conflict where both sides are kept, a one-line red) goes to the `Agent`
   tool's `merge-fixer`, its prompt the PR, its branch and the hand-back line;
   put `hold` on first and take it off after reading what it pushed (a merge of
   `main` keeps a `queue` verdict; its own commit reads `round`). A resolution
   that needs a compile to trust (a split, a dispatcher, system
   order, `Cargo.lock`), or one `merge-fixer` stopped on, goes to a fresh
   routine.
3. **After a merge:** `make reclaim`, which `make queue-quiet` runs itself (removes merged worktrees and deletes
   finished local branches; keeps unpushed work, a lock, and a worktree in use: a process standing in it or running
   a program from it, or a write in the last hour), then re-read the board. A helper's worktree survives it while
   something runs there or was written within that hour; a longer pause (a build kept to read results later, a
   session that may die) needs `git worktree lock --reason …`.
   A merge says nothing of its record: `make checks SINCE=<last run>` lists each merged PR's `Improvements:`,
   to decide on (`independent-review`, *Answering the findings*, step 1).
