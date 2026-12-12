"""What a Bash command would run, for the ready gate (#2804): heredoc bodies dropped,
newlines made `;`, and each simple command paired with the `cd` chain before it.

The gate looks for a ready call among a command's words. Text the shell does not run
(a heredoc body that quotes `gh pr create`, a quoted string) must not count, and a
`cd <worktree> && gh pr ready` runs in the worktree, not the session's checkout.
Stdlib only.
"""

from __future__ import annotations

import os
import re
import shlex

HEREDOC = re.compile(r"<<(-?)\s*(['\"]?)([A-Za-z_]\w*)\2")


def _skip_bodies(command: str, start: int, pending: list[tuple[str, bool]]) -> int:
    """The index just past the heredoc bodies that begin at `start`, each ended by its word's line."""
    pos = start
    for word, dash in pending:
        while pos < len(command):
            end = command.find("\n", pos)
            end = len(command) if end < 0 else end
            line, pos = command[pos:end], end + 1
            if (line.strip() if dash else line) == word:
                break
    return pos


def simplify(command: str) -> str:
    """The command with heredoc bodies removed and every unquoted newline turned into `;`."""
    out: list[str] = []
    pending: list[tuple[str, bool]] = []
    quote, i = None, 0
    while i < len(command):
        c = command[i]
        if quote:
            out.append(c)
            if c == "\\" and quote == '"' and i + 1 < len(command):
                out.append(command[i + 1])
                i += 1
            elif c == quote:
                quote = None
        elif c == "\\" and i + 1 < len(command):
            out.append(command[i:i + 2])
            i += 1
        elif c in "'\"":
            quote = c
            out.append(c)
        elif c == "#" and (i == 0 or command[i - 1] in " \t\n;&|("):
            end = command.find("\n", i)
            i = (len(command) if end < 0 else end) - 1
        elif command.startswith("<<<", i):
            out.append("<<<")
            i += 2
        elif c == "<" and (m := HEREDOC.match(command, i)):
            pending.append((m[3], bool(m[1])))
            i = m.end() - 1
        elif c == "\n":
            out.append(" ; ")
            i = _skip_bodies(command, i + 1, pending) - 1
            pending = []
        else:
            out.append(c)
        i += 1
    return "".join(out)


def tokens(command: str) -> list[list[str]]:
    """The command's simple commands, each as its words (a shell-ish split)."""
    text = simplify(command)
    try:
        words = shlex.split(text, posix=True)
    except ValueError:
        words = text.split()
    out, cur = [], []
    for word in words:
        if word in ("&&", "||", ";", "|") or word.endswith(";"):
            word = word.rstrip(";")
            if word and word not in ("&&", "||", "|"):
                cur.append(word)
            out.append(cur)
            cur = []
        else:
            cur.append(word)
    return [c for c in out + [cur] if c]


def chain(command: str) -> list[tuple[list[str], str | None]]:
    """Each simple command with the directory the `cd`s before it lead to (relative to
    where the call started, `None` when none ran). `git -C` and `gh -R` do not count."""
    cd: str | None = None
    out = []
    for words in tokens(command):
        if words[0] == "cd" and len(words) > 1 and not words[1].startswith("-"):
            cd = os.path.join(cd, words[1]) if cd else words[1]
        out.append((words, cd))
    return out
