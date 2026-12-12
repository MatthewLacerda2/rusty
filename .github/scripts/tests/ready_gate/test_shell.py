"""What a Bash command runs: heredoc and quoted text is no call, and a `cd` moves the checkout."""

from __future__ import annotations

import os
import subprocess
import tempfile
import unittest
from unittest import mock

import ready_gate
from ready_gate import JUDGED, Ready, ready_call, workdir

ISSUE = "cat > body.md <<'EOF'\nrun:\n  gh pr create --title t\n  gh pr ready 5\nEOF\ngh issue create --body-file body.md"


def bash(command: str) -> Ready | None:
    return ready_call("Bash", {"command": command})


class Quoted(unittest.TestCase):
    def test_a_heredoc_body_quoting_a_ready_call_is_no_call(self):
        self.assertIsNone(bash(ISSUE))
        self.assertIsNone(bash(ISSUE.replace("<<'EOF'", "<<EOF")))
        self.assertIsNone(bash("cat <<-'EOF'\n\tgh pr ready 5\n\tEOF\necho done"))

    def test_a_quoted_string_over_several_lines_is_no_call(self):
        self.assertIsNone(bash('gh issue create --body "see:\ngh pr create --title t\nok"'))
        self.assertIsNone(bash("echo 'a\ngh pr ready 5'"))

    def test_a_real_call_after_a_heredoc_is_matched(self):
        self.assertEqual(bash("cat > b.md <<'EOF'\ntext\nEOF\ngh pr ready 8"), Ready(None, 8))
        self.assertEqual(bash("cat b.md <<EOF && gh pr ready 8\ntext\nEOF"), Ready(None, 8))

    def test_a_ready_call_that_takes_a_heredoc_is_matched(self):
        found = bash("gh pr create --title t --body-file - <<'EOF'\nbody\nEOF")
        self.assertEqual(found, Ready(None, branch=None))

    def test_a_comment_is_no_command_and_opens_no_quote_or_heredoc(self):
        self.assertEqual(bash("# don't forget\ngh pr ready 5"), Ready(None, 5))
        self.assertEqual(bash("# see <<EOF\ngh pr ready 5"), Ready(None, 5))
        self.assertIsNone(bash("# gh pr ready 5\necho hi"))
        self.assertIsNone(bash("echo a#b 'x\ngh pr ready 5'"))

    def test_a_here_string_is_no_heredoc(self):
        self.assertEqual(bash("cat <<<word\ngh pr ready 5"), Ready(None, 5))
        self.assertEqual(bash('cat <<< "text"\ngh pr ready 5'), Ready(None, 5))

    def test_an_unterminated_heredoc_or_quote_does_not_crash(self):
        self.assertIsNone(bash("cat <<'EOF'\ngh pr ready 5"))
        self.assertIsNone(bash("echo 'open\ngh pr ready 5"))


class Cd(unittest.TestCase):
    def test_the_cd_before_the_call_is_recorded(self):
        self.assertEqual(bash("cd a && gh pr ready 3").cd, "a")
        self.assertEqual(bash("cd a; cd b\ngh pr create --title t").cd, "a/b")
        self.assertEqual(bash("cd /abs && cd rel && gh pr ready 3").cd, "/abs/rel")
        self.assertIsNone(bash("gh pr ready 3").cd)

    def test_a_cd_after_the_call_and_git_dash_c_do_not_move_it(self):
        self.assertIsNone(bash("gh pr ready 3 && cd a").cd)
        self.assertIsNone(bash("git -C a status && gh pr ready 3 -R o/r").cd)


def repo(path: str) -> None:
    subprocess.run(["git", "init", "-q", path], check=True)


class Workdir(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.main, self.tree, self.bare = (os.path.join(self.tmp.name, n) for n in ("main", "tree", "bare"))
        for path in (self.main, self.tree):
            repo(path)
        os.mkdir(self.bare)

    def test_a_cd_into_another_checkout_is_judged_there(self):
        ready = Ready(None, 1, cd=self.tree)
        self.assertEqual(workdir({"cwd": self.main}, ready), self.tree)
        self.assertEqual(workdir({"cwd": self.main}, Ready(None, 1, cd="../tree")), os.path.join(self.main, "../tree"))

    def test_no_cd_or_one_outside_any_checkout_keeps_the_event_cwd(self):
        self.assertEqual(workdir({"cwd": self.main}, Ready(None, 1)), self.main)
        self.assertEqual(workdir({"cwd": self.main}, Ready(None, 1, cd=self.bare)), self.main)
        self.assertEqual(workdir({"cwd": self.main}, Ready(None, 1, cd="missing")), self.main)

    def test_the_copy_a_worktree_runs_takes_its_cwd_as_final(self):
        with mock.patch.dict(os.environ, {JUDGED: "1"}):
            self.assertEqual(workdir({"cwd": self.main}, Ready(None, 1, cd=self.tree)), self.main)


class Delegation(unittest.TestCase):
    def test_main_hands_a_cd_into_a_worktree_to_its_script_with_the_final_cwd(self):
        ran = []
        event = {"tool_name": "Bash", "cwd": "/session", "tool_input": {"command": "cd /w && gh pr ready 2"}}
        with mock.patch("sys.stdin"), mock.patch("json.load", return_value=event), \
                mock.patch.object(ready_gate, "toplevel", return_value="/w"), \
                mock.patch("pathlib.Path.is_file", return_value=True), \
                mock.patch("subprocess.run", side_effect=lambda *a, **k: ran.append((a, k)) or mock.Mock(returncode=0)), \
                mock.patch.object(ready_gate, "workdir", return_value="/w"):
            self.assertEqual(ready_gate.main(), 0)
        self.assertIn('"cwd": "/w"', ran[0][1]["input"])
        self.assertEqual(ran[0][1]["env"][JUDGED], "1")


if __name__ == "__main__":
    unittest.main()
