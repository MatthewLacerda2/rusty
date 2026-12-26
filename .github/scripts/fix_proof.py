#!/usr/bin/env python3
"""`make fix-proof PR=<n>`: run a bug fix's new tests on the code without the fix.

The rule and its incidents are in `fixproof/__init__.py`. This is the I/O: the
pull request and its issues' labels over REST (`ghrest`), the merge base and the
tree it is laid in with `git`, the runs with `cargo nextest`
(in the cargo workspace that builds each test file) and `unittest`.

- `--pr N`: the pull request; `--branch NAME` finds the open one whose head is
  that branch (a dispatch run has no pull request in its event), and passes when
  there is none.
- `--early`: the word `make gates` says first on a bug's branch with no test to
  run (`fixproof/early.py`); it never fails.
- `--decide`: only say whether the tests must run, and write `prove=true|false`
  to `$GITHUB_OUTPUT` when set, so CI installs a toolchain only for a bug fix.
- `--in-place`: lay the merge base in this checkout (CI's throwaway one, whose
  `target/` the cache warmed) instead of a worktree under `.claude/worktrees/`,
  which keeps its own `target/` and is reused by the next run on that pull request.

Exit 0 proved (or nothing owed), 1 not proved, 2 the check could not decide.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path

import ghrest
from fixproof import decide, early, picked, runs, tree, verdict

ROOT = Path(__file__).resolve().parents[2]


def sh(cmd: list[str], cwd: Path, echo: bool = False) -> tuple[int, str]:
    """Run `cmd` in `cwd`; its output, also printed when `echo` (a build's log)."""
    done = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, check=False)
    out = done.stdout + done.stderr
    if echo:
        print(out, end="", flush=True)
    return done.returncode, out


def git(args: list[str], cwd: Path) -> tuple[int, str]:
    return sh(["git", *args], cwd)


def gh(path: str) -> object | None:
    code, out = sh(["gh", "api", path], ROOT)
    return json.loads(out) if code == 0 and out.strip() else None


def find_pull(repo: str, number: int | None, branch: str | None) -> dict | None:
    if number is not None:
        rest = gh(f"repos/{repo}/pulls/{number}")
        if not isinstance(rest, dict):
            sys.exit(f"fix-proof: cannot read pull request #{number} over REST")
        return rest
    owner = repo.split("/")[0]
    found = gh(f"repos/{repo}/pulls?state=open&head={owner}:{branch}")
    return found[0] if isinstance(found, list) and found else None


def labels_of(repo: str, n: int) -> list[str] | None:
    issue = gh(f"repos/{repo}/issues/{n}")
    return [label["name"] for label in issue.get("labels", [])] if isinstance(issue, dict) else None


def merge_base(rest: dict) -> tuple[str, str]:
    """`(merge base, head)` of the pull request, fetching both."""
    head, base_ref, number = rest["head"]["sha"], rest["base"]["ref"], rest["number"]
    if sh(["git", "cat-file", "-e", head], ROOT)[0] != 0:
        sh(["git", "fetch", "-q", "origin", f"pull/{number}/head"], ROOT)
    sh(["git", "fetch", "-q", "origin", base_ref], ROOT)
    code, out = sh(["git", "merge-base", f"origin/{base_ref}", head], ROOT)
    for _ in range(4):  # a shallow clone (a cloud session's) holds no merge base yet
        if code == 0 or sh(["git", "rev-parse", "--is-shallow-repository"], ROOT)[1].strip() != "true":
            break
        sh(["git", "fetch", "-q", "--deepen=400", "origin", base_ref, f"pull/{number}/head"], ROOT)
        code, out = sh(["git", "merge-base", f"origin/{base_ref}", head], ROOT)
    if code != 0:
        raise RuntimeError(f"no merge base of origin/{base_ref} and {head[:12]}")
    return out.strip(), head


def checkout(root: Path, number: int, base: str, in_place: bool) -> Path:
    """The tree the merge base is laid in, checked out clean at `base`."""
    if in_place:
        if sh(["git", "status", "--porcelain", "--untracked-files=no"], root)[1].strip():
            raise RuntimeError("--in-place needs a clean checkout")
        sh(["git", "checkout", "-q", "--detach", base], root)
        return root
    where = root / ".claude" / "worktrees" / f"fix-proof-{number}"
    if not where.exists():
        if sh(["git", "worktree", "add", "-q", "--detach", str(where), base], root)[0] != 0:
            raise RuntimeError(f"git worktree add {where} failed")
    sh(["git", "checkout", "-q", "--detach", "-f", base], where)
    sh(["git", "clean", "-q", "-fd", "--exclude=target"], where)
    return where


def take_back(at: Path, base: str, head: str, back: list[str], laid: list[str]) -> None:
    for path in back:
        print(f"  {path}: holds no test and does not build without the fix; taken back out", flush=True)
        tree.take_back(git, at, base, head, path, laid)


def prove(root: Path, number: int, base: str, head: str, in_place: bool = False) -> int:
    """Lay `head`'s test files over `base` and run their tests; the exit status."""
    started = time.monotonic()
    print(f"fix-proof: merge base {base[:12]}, head {head[:12]}", flush=True)
    at = checkout(root, number, base, in_place)
    found = tree.changes(git, root, base, head)
    laid = tree.lay(git, at, base, head, found)
    for note in laid.notes:
        print(f"  {note}")
    rust, python = picked.selection(git, at, base, head, laid.files, laid.undeclared)
    kinds = {p: k for k, paths in laid.files.items() for p in paths}
    inline = picked.inline_tests(git, at, base, head, found, kinds)
    outcomes = [runs.Outcome(unbuilt=[f"{p}: not built without the fix" for p in laid.undeclared])]
    for workspace, names in sorted(rust.items()):
        print("".join(f"  runs: {n}{f' (in {workspace}/)' if workspace else ''}\n" for n in sorted(names)), end="")
        mine = [f for f in laid.files.get("rust", []) if runs.workspace_of(at, f) == workspace]
        files = [f for f in mine if picked.can_prove(at, f)]
        outcomes.append(runs.rust(lambda c, w: sh(c, w, echo=True), at, sorted(names), files, workspace,
                                  tuple(f for f in mine if f not in files),
                                  lambda back: take_back(at, base, head, back, laid.files["rust"])))
    for top, ids in python.items():
        print("".join(f"  runs: {i}\n" for i in ids), end="")
        outcomes.append(runs.python(lambda c, w: sh(c, w, echo=True), at / top, ids))
    status, lines = verdict(outcomes, sum(map(len, rust.values())) + sum(map(len, python.values())) + len(laid.undeclared), inline)
    print("\n".join(lines))
    print(f"fix-proof: took {time.monotonic() - started:.0f} s")
    return status


def early_word() -> str | None:
    """[`early.word`] for this checkout, its labels read over REST when asked for
    (`--early`, which `make gates` runs)."""
    try:
        return early.word(git, ROOT, lambda n: labels_of(ghrest.slug(), n))
    except (OSError, RuntimeError, ValueError):
        return None  # no `gh`, or git or REST saying something unreadable: CI still judges


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--pr", type=int)
    ap.add_argument("--branch")
    ap.add_argument("--decide", action="store_true")
    ap.add_argument("--in-place", action="store_true")
    ap.add_argument("--early", action="store_true", help="warn about this branch (no pull request needed)")
    args = ap.parse_args(argv)
    if args.early:
        if word := early_word():
            print(word, flush=True)
        return 0
    if (args.pr is None) == (args.branch is None):
        ap.error("give exactly one of --pr N and --branch NAME")
    repo = ghrest.slug()
    rest = find_pull(repo, args.pr, args.branch)
    decision = decide.decide(rest, lambda n: labels_of(repo, n)) if rest else \
        decide.Decision(False, f"fix-proof: no open pull request has head {args.branch}: nothing to prove.")
    print(decision.why, flush=True)
    if args.decide:
        if os.environ.get("GITHUB_OUTPUT"):
            with open(os.environ["GITHUB_OUTPUT"], "a") as f:
                f.write(f"prove={'true' if decision.prove else 'false'}\n")
        return 0
    if not decision.prove:
        return 0
    try:
        base, head = merge_base(rest)
        return prove(ROOT, rest["number"], base, head, args.in_place)
    except RuntimeError as e:
        print(f"fix-proof: cannot decide: {e}")
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
