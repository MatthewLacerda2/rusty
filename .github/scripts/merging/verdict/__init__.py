"""Whether pull request N has really been checked ([`decide.judge`]).

Before any run is read, whether it may claim what it claims: [`closing`] (never
close a `planning` or `human` issue, or a wrong number) and [`protocol`] (a branch
named for an issue names it; a missing **Gates** line is a warning), #927.

Exits 0 when CI genuinely ran on the head commit and passed, and non-zero with
a reason otherwise. It is the last thing the merge routine does before
`gh pr merge`, and it exists because "the checks look green" and "the checks
ran" are not the same claim. Ported from scorsese (#486), whose incidents the
reasoning below cites as scorsese#N.

**GitHub's own check is coarser than this one.** `main`'s ruleset
(`.github/rulesets/main.json`, #491; `make ruleset` says whether it is live)
requires `ci-gate` and `lint-gate` to pass on the head, which stops a red or
unbuilt pull request — but a draft's run leaves both gates green with nothing
built, and on 2026-10-30 #1603's `ready_for_review` run listed no `ci-gate` for
14 minutes, while the draft's green one stood on the same commit. Every answer
here that is not an explicit pass is a refusal, and an absent check is never
read as a green one.

## Two workflows, and why neither's green is the other's

A pull request here is checked by two workflows, `ci` (`ci.yml`) and `lint`
(`lint.yml`). Each collapses its gating jobs into one verdict job — `ci-gate`
and `lint-gate` — and **both must pass on the head commit**, because they
check different things: `ci` builds and tests, `lint` runs clippy, rustdoc and
the tools/lint gates. A green `ci` beside a missing `lint` is half a check.

**A gate job that passed is not yet evidence anything ran.** Both gates run
unless the run was cancelled (`!cancelled()`, #515) and pass when their gated jobs *succeeded or were skipped*. On a
draft every gated job skips by design — so a draft's run concludes success,
gate green, with nothing compiled. That is scorsese#153's shape: push to a
draft, mark it ready seconds later, and the `ready_for_review` run sometimes
never appeared, leaving a ready pull request whose only run is the draft's.
Since #2789 readying starts no run at all, so that is the usual shape of a
ready pull request until a push or a dispatch builds its head
(`merging/queue/proof.py`, which the queue runs on a head it takes unpushed). So a
run counts only when its gate passed **and** at least one gated job itself
concluded success ([`decide.ran_something`]). [`WORKFLOWS`] names the gated jobs, and a
test holds that list to each gate's `needs:` in the workflow files.

A Markdown-only pull request passes that test honestly: `build-test` and `lint`
still *run*, with their steps skipped, and report success (#218 is why the jobs
run rather than skip). Nothing compiled, by design, and the verdict says so.

**Except the Markdown code reads ([`changes.CODE_DOCS`]):** `docs/api/`, which the
API-doc drift, layout and example tests parse, and the two files `session-mcp` and the
build embed. CLAUDE.md treats a pull request touching one as code, and since #525 so
does CI's `code` filter, so its build steps run. The pass still asks for proof: when
every change is Markdown and one is a code doc, the `build-test` step that runs the
dev-feature tests must have concluded success ([`changes.drift_ran`]).
"""
