"""Which tool calls ready a pull request, and the escape that lets one through."""

from __future__ import annotations

import unittest

from ready_gate import ESCAPE, Ready, escape, ready_call

REPO = "MatthewLacerda2/rusty"


def bash(command: str) -> Ready | None:
    return ready_call("Bash", {"command": command})


class BashCalls(unittest.TestCase):
    def test_gh_pr_ready_is_flagged_by_number_url_or_branch(self):
        self.assertEqual(bash("gh pr ready 12"), Ready(None, 12))
        self.assertEqual(bash(f"gh pr ready https://github.com/{REPO}/pull/34"), Ready(None, 34))
        self.assertEqual(bash(f"gh pr ready -R {REPO}"), Ready(REPO, branch=None))
        self.assertEqual(bash("cd x && gh pr ready 2787-slug"), Ready(None, branch="2787-slug", cd="x"))
        self.assertEqual(bash("git push\ngh pr ready 5"), Ready(None, 5))

    def test_the_rest_route_and_graphql_are_flagged(self):
        self.assertEqual(bash(f"gh api -X POST repos/{REPO}/pulls/7/ccr/ready_for_review"), Ready(REPO, 7))
        self.assertEqual(bash("gh api graphql -f query='mutation { markPullRequestReadyForReview }'"),
                         Ready(None))

    def test_creating_a_pull_request_that_is_not_a_draft_is_flagged(self):
        self.assertEqual(bash("gh pr create --title t --body b"), Ready(None, branch=None))
        self.assertEqual(bash(f"gh api repos/{REPO}/pulls -f title=t -f head=feat -f base=main"),
                         Ready(REPO, branch="feat"))

    def test_drafting_undoing_and_reading_pass(self):
        for command in ("gh pr ready 12 --undo", "gh pr create --draft --title t", "gh pr create -d",
                        f"gh api repos/{REPO}/pulls/7/ccr/convert_to_draft -X POST",
                        f"gh api repos/{REPO}/pulls -f title=t -f head=x -F draft=true",
                        f"gh api repos/{REPO}/pulls/7", f"gh api 'repos/{REPO}/pulls?state=open'",
                        "git pull origin main", "echo gh pr ready", "make gates",
                        "grep -n markPullRequestReadyForReview ready_gate.py",
                        "cat > t.py <<'EOF'\nx = bash(\"gh pr ready 12\")\nEOF"):
            self.assertIsNone(bash(command), command)


class McpCalls(unittest.TestCase):
    def test_setting_draft_false_is_flagged_whatever_the_tool(self):
        args = {"owner": "o", "repo": "r", "pullNumber": 5, "draft": False}
        self.assertEqual(ready_call("mcp__github__update_pull_request", args), Ready("o/r", 5))
        self.assertEqual(ready_call("mcp__x__edit_pr", {**args, "draft": "false"}), Ready("o/r", 5))

    def test_a_ready_for_review_tool_and_a_non_draft_create_are_flagged(self):
        self.assertEqual(ready_call("mcp__github__mark_pr_ready_for_review", {"pull_number": 9}), Ready(None, 9))
        self.assertEqual(ready_call("mcp__plugin_engineering_github__create_pull_request",
                                    {"owner": "o", "repo": "r", "head": "o:feat"}), Ready("o/r", branch="feat"))

    def test_drafts_and_other_tools_pass(self):
        self.assertIsNone(ready_call("mcp__github__create_pull_request", {"head": "x", "draft": True}))
        self.assertIsNone(ready_call("mcp__github__update_pull_request", {"pullNumber": 5, "title": "t"}))
        self.assertIsNone(ready_call("mcp__github__update_pull_request", {"pullNumber": 5, "draft": True}))
        self.assertIsNone(ready_call("mcp__Gmail__update_draft", {"draftId": "d"}))
        self.assertIsNone(ready_call("Edit", {"file_path": "ready.md", "draft": False}))


class Escape(unittest.TestCase):
    def test_a_reason_in_the_command_or_the_environment_lets_it_through(self):
        command = {"command": f'{ESCAPE}="the orchestrator\'s doc PR" gh pr ready 3'}
        self.assertEqual(escape("Bash", command, {}), "the orchestrator's doc PR")
        self.assertEqual(escape("mcp__github__update_pull_request", {}, {ESCAPE: "docs only"}), "docs only")

    def test_no_reason_is_no_escape(self):
        self.assertIsNone(escape("Bash", {"command": "gh pr ready 3"}, {}))
        self.assertIsNone(escape("Bash", {"command": f'{ESCAPE}="" gh pr ready 3'}, {}))
        self.assertIsNone(escape("mcp__github__update_pull_request", {}, {ESCAPE: "  "}))


if __name__ == "__main__":
    unittest.main()
