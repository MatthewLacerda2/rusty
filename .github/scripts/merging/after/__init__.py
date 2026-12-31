"""After a merge: the scoped mutation run its description asks for (#1934).

Mutation is a signal, never a gate (CLAUDE.md, *Gates vs. signals*), but in a
batch it was costing the gates. Every cloud coder dispatched
`mutants-on-request.yml` on its branch in the same step as readying, so on
2026-11-08 six scoped runs held runners beside the weekly sweep's seven (a
sweep since retired, #2369) while nine `ci` and six `lint` runs queued behind
them, each gating run waiting 20-40 minutes to start with eight pull requests
in the merge queue. GitHub cannot rank one workflow over another, and the
workflow's one-run-per-branch group could only cap a branch, never the account.

So the orchestrator or the operator **asks**, never the coder, and the queue
**dispatches, after the merge**:

- **The ask is a line in the description**, `Mutation: diff` or
  `Mutation: <globs>` ([`ask.requested`]), the globs by spaces or
  commas, passed as written to `mutants-scope.py`, which splits them (#2201). A line
  rather than a label, since it carries the scope; an absent or unreadable one asks for nothing.
- **The run is on `main`, at the squash commit** ([`ask.inputs`]): `diff`
  becomes the commit's own Rust change against its parent (the
  `mutants-scope.py` rules, `--commit`), which is the branch's diff as it
  landed, so the same mutants are asked about. Globs keep that diff to the
  files they name, never widen it to whole files (#2371), so a `Mutation:`
  line can only make the ask smaller; globs that match no changed file plan
  nothing and the run ends green, an answer like any other. A commit that
  changed no Rust is not dispatched: it would plan nothing.
- **The report goes to the merged pull request**: the run carries its
  number as the `pr` input, since a run on `main` has no branch to look the
  pull request up by.
- **At most [`slots.CAP`] at once**; the rest wait in the queue's own state
  ([`slots.FILE`], beside the hand-back memory), so a restart loses none and
  a full cap never drops one ([`slots.pump`]). Nothing is lost to GitHub's one
  pending run per concurrency group either: on `main` each run is its own group.

- **Nothing waiting is lost to a fault** (the independent review of PR
  #1935): a network failure (`verdict.github.transient`, #847's lesson) keeps
  a request's place and its [`slots.TRIES`]; a merged pull request is noted by
  number first and its description read on the next pass, so a failed read is
  retried like a refused dispatch; the file is the state, read and written
  under its lock by every call, so a named take beside the watch shares the
  cap; and an entry the file cannot give in the right types is dropped and
  said, never raised into the watch.

Losing nothing costs little: a scoped run takes up to 2 h 45, and the queue
usually merged the branch before its report came anyway (#912's comment on
the merged pull request). A failure here is a lost signal, never a stopped
queue: every call fails soft and is tried again on the next pass.
"""
