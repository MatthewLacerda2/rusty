# Filing a bug

The same kind of bug patched one instance at a time, each review finding the
next, is what this prevents. Whoever files a bug (CLAUDE.md, *An agent files what someone hit*: an agent from
its own finding, labelled `agent`, or the orchestrator when the operator asks for
one) takes these steps first:

0. **Checks it is worth an issue**: the work, a test or a play-test ran into it
   (a wrong result, a capability the engine lacks), or a named input reaches it as a crash, data loss, a sandbox escape or a
   determinism break. An edge nobody can hit, a stronger test or a nit is a line in
   the PR, or dropped; a finding that questions
   a decision is a comment on the open `Decisions for the operator [date]` issue (`cloud-brief.md`), never an issue.
1. **Looks for earlier cases** of its kind, open and closed, by symbol, module
   and wording. `gh search issues` answers 403 in a cloud session; there, page
   `gh api 'repos/MatthewLacerda2/rusty/issues?state=all&per_page=100&page=N'` and
   grep titles and bodies (write the repository out: gh may fail to resolve
   `{owner}/{repo}` through a cloud session's proxy remote).
2. **Classes it: a case or a symptom**, even the first time. A case is a discrete
   slip; a symptom is an underlying problem that will produce more.
3. **For a symptom, files the fix that scales**: a type, a lint rule, a shared or
   property test, one API. The instance becomes its sub-issue
   (`gh api -X POST repos/MatthewLacerda2/rusty/issues/<root>/sub_issues -F
   sub_issue_id=<instance id>`: `-F`, an integer, and the issue's `id`, not its
   number),
   never its own PR. An instance of an **open** root issue is folded into it: a
   comment on the root, or a sub-issue of it, never a sibling issue.
4. **Once is a case; twice is a root.** The second case of a kind with no root
   issue triggers one, naming the root (the cause, a tool, a check). A kind of
   bug counts, not only the same bug, if it happened. The same holds beyond bugs:
   a cause that recurs (a re-brief's, a review round's) gets its fix at the root.

Every bug issue carries one line, `Kind:`, exactly one of:

- `Kind: #N`: an instance of root issue N, which is also its sub-issue parent;
- `Kind: case — searched <terms>`: a discrete slip, with the search that found no
  kin;
- `Kind: root`: the root issue itself.

`make board` lists an open `bug` issue (not `planning`) without the line, with
more than one, or with a form not listed above; a `case` that names no search;
a `Kind: #N` whose sub-issue parent is not N; and a `case` or `root` that has a
sub-issue parent. It reads the line past list, quote, bold and
backtick markup, and ignores one inside a fenced code block.
