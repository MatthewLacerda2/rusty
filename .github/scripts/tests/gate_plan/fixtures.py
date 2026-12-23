"""The workspace the gate-plan tests plan against, and the repository's own recipes."""

from __future__ import annotations

import gate_plan
import gate_run

CI = (gate_plan.ROOT / gate_plan.CI).read_text()
MAKEFILE = (gate_plan.ROOT / "Makefile").read_text()
RECIPES = gate_run.recipes(MAKEFILE, CI)
MEMBERS = {"": "rusty", "crates/physics": "rusty-physics", "crates/core": "rusty-core",
           "crates/time": "rusty-time"}
#: Who reads the code-read Markdown in this workspace.
SOURCES = {
    "crates/core/src/project/agent.rs": 'const T: &str = include_str!("game_claude.md");',
    "tests/main.rs": "mod api_doc_drift;",
    "tests/api_doc_drift.rs": '#[test]\nfn drifts() { read("docs/api/"); }',
}


def plan(*paths: str) -> gate_plan.Plan:
    return gate_plan.plan(list(paths), MEMBERS, CI, sources=SOURCES)


def steps(*paths: str) -> list[tuple[str, list[list[str]]]]:
    return gate_run.steps(plan(*paths), RECIPES)
