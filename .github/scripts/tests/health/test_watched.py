"""`main-health` watches one list of workflows: its workflow's `workflow_run.workflows`
and its script's `WATCHED` name the same ones, and each exists."""

from __future__ import annotations

import re
import unittest

from tests import SCRIPTS
from tests.workflows import read, repo_workflows


def watch_faults(yml: str, sh: str, names: set[str]) -> list[str]:
    """Where the two lists disagree, or name a workflow not in `names`."""
    listed = re.search(r"^    workflows: \[(.*)\]$", yml, re.M)
    watched = re.search(r"^WATCHED='(.*)'$", sh, re.M)
    if not listed or not watched:
        return ["cannot read the watched workflows"]
    yml_set = {w.strip() for w in listed.group(1).split(",")}
    sh_set = set(watched.group(1).split())
    faults = [] if yml_set == sh_set else [f"the workflow lists {sorted(yml_set)}, the script {sorted(sh_set)}"]
    return faults + [f"no workflow is named `{w}`" for w in sorted((yml_set | sh_set) - names)]


class Watched(unittest.TestCase):
    def test_both_lists_name_the_same_workflows(self):
        names = {m[1] for text in repo_workflows().values() if (m := re.search(r"^name: (\S+)$", text, re.M))}
        self.assertEqual(watch_faults(read("main-health.yml"), (SCRIPTS / "main-health.sh").read_text(), names), [])

    def test_the_check_flags_a_drift_and_a_workflow_that_is_gone(self):
        yml, sh, names = "    workflows: [ci, lint]\n", "WATCHED='ci lint'\n", {"ci", "lint"}
        self.assertEqual(watch_faults(yml, sh, names), [])
        self.assertNotEqual(watch_faults(yml, "WATCHED='ci'\n", names), [])
        self.assertNotEqual(watch_faults(yml, sh, {"ci"}), [])
        self.assertNotEqual(watch_faults("", sh, names), [])


if __name__ == "__main__":
    unittest.main()
