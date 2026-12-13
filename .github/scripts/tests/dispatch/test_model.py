"""#2490, #2630, #2824: the coder's model, by the picker's five rules, first match wins."""

from __future__ import annotations

import unittest

from dispatch import brief, model, routine
from tests.dispatch.test_routine import BRIEF_URL, NOW

#: `main`'s directories as rule 3 reads them, with one stored-format marker.
MAIN = model.Tree(frozenset({"crates", "crates/ui", "crates/ui/src", "crates/ui/src/text", "crates/render",
                             "crates/render/src", "crates/scene", "crates/scene/src", "crates/scene/src/io",
                             "crates/navigation", "crates/navigation/src", "crates/navigation/src/agents",
                             "docs", "docs/api", ".github", ".github/scripts"}),
                  {"crates/scene/src/io/mod.rs": "the scene file"})


def tree() -> model.Tree:
    return MAIN


def issue(*labels: str, body: str = "") -> dict:
    return {"number": 7, "state": "open", "body": body, "labels": [{"name": n} for n in labels]}


def pick(*labels: str, body: str = "", force: bool = False) -> model.Choice:
    return model.choose(issue(*labels, body=body), force=force, tree=tree)


def briefed(body: str, who: str = "OWNER") -> dict:
    return {"body": body, "author_association": who, "created_at": "2026-11-22T10:00:00Z", "user": {"login": "o"}}


class Rule1ModelLine(unittest.TestCase):
    def test_each_accepted_value_maps_to_its_id(self):
        for name, wanted in model.MODELS.items():
            for line in (f"Model: {name}", f"model: {name.upper()} \r", f"  Model:{name}"):
                with self.subTest(line):
                    self.assertEqual(pick(body=f"intro\n{line}\nrest").model, wanted)
        made = routine.body(42, "t", BRIEF_URL, "e", "o/r", NOW, model=model.HAIKU)
        self.assertEqual(made["job_config"]["ccr"]["session_context"]["model"], "claude-haiku-5-5")

    def test_the_line_wins_over_a_label_and_a_risk(self):
        picked = pick("architecture", "opus", body="Model: haiku\n`crates/render/src/x.rs`")
        self.assertEqual(picked, model.Choice(model.HAIKU, "the issue's `Model: haiku` line"))

    def test_prose_or_a_fenced_line_is_no_line(self):
        for body in ("**Suggested model: Opus**", "```lua\nmodel: player.glb\n```", "Model: the mesh it reads",
                     "~~~\nModel: gpt\n~~~"):
            with self.subTest(body):
                self.assertEqual(pick("bug", body=body), model.Choice(model.SONNET, "the default"))

    def test_an_unknown_value_or_two_lines_is_refused_naming_the_accepted_ones(self):
        for body in ("Model: gpt", "Model:", "```\n```\nModel: gpt", "Model: opus\nModel: sonnet"):
            with self.subTest(body), self.assertRaises(ValueError) as raised:
                pick(body=body)
            self.assertIn("haiku, opus, sonnet", str(raised.exception))

    def test_fable_is_refused_by_name_never_clamped(self):
        with self.assertRaises(ValueError) as raised:
            pick(body="Model: Fable")
        self.assertIn("`Model: Fable` is refused", str(raised.exception))
        with self.assertRaises(brief.Refused):
            brief.read(issue(body="Model: fable"), [briefed("Brief\nTouches: x\n")])


class Rule2Label(unittest.TestCase):
    def test_each_model_label_picks_its_model(self):
        for name, wanted in model.MODELS.items():
            with self.subTest(name):
                self.assertEqual(pick("bug", name), model.Choice(wanted, f"labelled `{name}`"))

    def test_a_label_wins_over_a_risk(self):
        self.assertEqual(pick("architecture", "sonnet", body="`crates/render/src/`").model, model.SONNET)

    def test_two_model_labels_are_refused_naming_both(self):
        with self.assertRaises(ValueError) as raised:
            pick("haiku", "opus")
        self.assertIn("`haiku`, `opus`", str(raised.exception))
        with self.assertRaises(brief.Refused):
            brief.read(issue("bug", "opus", "sonnet"), [briefed("Brief\nTouches: x\n")])

    def test_a_sonnet_issue_keeps_its_model_however_often_it_came_back(self):
        self.assertFalse(hasattr(model, "ESCALATE"))
        with self.assertRaises(TypeError):
            model.choose(issue("sonnet"), 5)


class Rule4And5(unittest.TestCase):
    def test_a_forced_documentation_only_issue_runs_on_haiku(self):
        self.assertEqual(pick("documentation", force=True).model, model.HAIKU)
        self.assertEqual(pick("documentation", "bug", force=True).model, model.SONNET)

    def test_everything_else_runs_on_sonnet(self):
        for labels in ((), ("bug",), ("infrastructure",), ("documentation",), ("minor",)):
            with self.subTest(labels):
                self.assertEqual(pick(*labels), model.Choice(model.SONNET, "the default"))

    def test_documentation_only_is_the_orchestrators_unless_forced_or_labelled(self):
        doc = issue("documentation")
        self.assertIn("the orchestrator writes it", model.stop(doc))
        with self.assertRaises(brief.Refused):
            brief.read(doc, [briefed("Brief\nTouches: x\n")])
        self.assertEqual(brief.read(doc, [briefed("Brief\nTouches: x\n")], force=True)["body"], "Brief\nTouches: x\n")
        for dispatched in (issue("documentation", "bug"), issue("documentation", body="Model: sonnet"),
                           issue("documentation", "haiku"), issue()):
            with self.subTest(dispatched["labels"]):
                self.assertIsNone(model.stop(dispatched))


if __name__ == "__main__":
    unittest.main()
