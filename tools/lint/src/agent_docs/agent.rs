use super::frontmatter::{block, value};

/// Claude Code's documented subagent keys (<https://code.claude.com/docs/en/sub-agents>,
/// *Supported frontmatter fields*): a key added there is added here.
pub const KEYS: &[&str] = &[
    "name",
    "description",
    "tools",
    "disallowedTools",
    "model",
    "permissionMode",
    "maxTurns",
    "autoCompactWindow",
    "skills",
    "mcpServers",
    "hooks",
    "memory",
    "background",
    "omitClaudeMd",
    "effort",
    "isolation",
    "color",
    "initialPrompt",
    "experimental",
];

/// The only models this project pins: Fable is dearer than the rule allows.
pub const ALIASES: &[&str] = &["opus", "sonnet", "haiku"];

/// The efforts this project runs at, `high` the most (`dispatch/model.py`'s `EFFORTS`).
pub const EFFORTS: &[&str] = &["low", "medium", "high"];

/// What every refusal ends on, so the reader learns the rule and not only the line.
pub const NOT_USED: &str = "Fable and efforts past `high` are not used in this project";

/// Definitions sharing one body, the model the only difference; the first is copied.
pub const FAMILIES: &[&[&str]] = &[
    &["coder", "coder-sonnet", "coder-haiku"],
    &["reviewer", "reviewer-sonnet", "reviewer-haiku"],
];

pub const PINS: &[(&str, &str)] = &[
    ("coder", "opus"),
    ("coder-haiku", "haiku"),
    ("coder-sonnet", "sonnet"),
    ("merge-fixer", "haiku"),
    ("reviewer", "opus"),
    ("reviewer-haiku", "haiku"),
    ("reviewer-sonnet", "sonnet"),
    ("shepherd", "opus"),
    ("sketcher", "sonnet"),
];

pub fn check(stem: &str, source: &str) -> Vec<(usize, String)> {
    let Some(lines) = block(source) else {
        let msg = "a subagent definition opens with `---`, its `name:`, `description:` \
                   and `model:`, and a closing `---`; without it Claude Code skips it";
        return vec![(1, msg.into())];
    };
    let mut found: Vec<(usize, String)> = unknown_keys(&lines).collect();
    match value(&lines, "name") {
        None => found.push((
            1,
            "the frontmatter has no `name:`; give the file's stem".into(),
        )),
        Some((at, n)) if n != stem => found.push((
            at,
            format!("the `name:` `{n}` must equal its file's stem, `{stem}`"),
        )),
        Some(_) => {}
    }
    match value(&lines, "description") {
        Some((_, d)) if !d.is_empty() => {}
        other => found.push((
            other.map_or(1, |(at, _)| at),
            "the `description:` is missing or empty; say when to dispatch it".into(),
        )),
    }
    found.extend(model_problem(stem, value(&lines, "model")));
    found.extend(effort_problem(value(&lines, "effort")));
    found
}

fn effort_problem(effort: Option<(usize, String)>) -> Option<(usize, String)> {
    let (at, e) = effort?;
    (!EFFORTS.contains(&e.as_str())).then(|| {
        (
            at,
            format!("`effort: {e}` is past `high`; use `medium`, or `low` or `high` where it is needed. {NOT_USED}"),
        )
    })
}

/// `.claude/settings.json`'s `model` and `effortLevel`, each held to the same rule.
pub fn settings(source: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (i, line) in source.lines().enumerate() {
        let Some((key, value)) = line.trim().split_once(':') else {
            continue;
        };
        let value = value.trim().trim_end_matches(',').trim_matches('"');
        let (allowed, what) = match key.trim().trim_matches('"') {
            "model" => (ALIASES, "model"),
            "effortLevel" => (EFFORTS, "effortLevel"),
            _ => continue,
        };
        if !allowed.contains(&value) {
            let msg = format!(
                "`{what}: {value}` is not one of {}; {NOT_USED}",
                allowed.join(", ")
            );
            found.push((i + 1, msg));
        }
    }
    found
}

/// The lines after the frontmatter: what a family shares.
pub fn body(source: &str) -> (usize, String) {
    let lines: Vec<&str> = source.lines().collect();
    let close = lines.iter().skip(1).position(|l| l.trim_end() == "---");
    let start = close.map_or(0, |c| c + 2);
    (start + 1, lines[start.min(lines.len())..].join("\n"))
}

fn unknown_keys<'a>(lines: &'a [&'a str]) -> impl Iterator<Item = (usize, String)> + 'a {
    lines.iter().enumerate().filter_map(|(i, l)| {
        if l.is_empty() || l.starts_with([' ', '\t', '#', '-']) {
            return None;
        }
        let key = l.split_once(':').map_or(*l, |(k, _)| k).trim();
        (!KEYS.contains(&key)).then(|| {
            (
                i + 2,
                format!(
                    "`{key}` is no key Claude Code reads in a subagent file, so it is \
                     ignored without a word; fix its spelling or drop it (the keys: \
                     `agent_docs::agent::KEYS`)"
                ),
            )
        })
    })
}

fn model_problem(stem: &str, model: Option<(usize, String)>) -> Option<(usize, String)> {
    let Some((at, m)) = model else {
        return Some((
            1,
            "the frontmatter has no `model:`, so it runs on whatever dispatched it; pin \
             one (`opus`, `sonnet` or `haiku`)"
                .into(),
        ));
    };
    if !ALIASES.contains(&m.as_str()) {
        return Some((
            at,
            format!(
                "`model: {m}` is not `opus`, `sonnet` or `haiku` (`inherit` follows the \
                 orchestrator, a full id stops following the latest); {NOT_USED}"
            ),
        ));
    }
    let pin = PINS.iter().find(|(name, _)| *name == stem)?.1;
    (m != pin).then(|| {
        (
            at,
            format!(
                "`{stem}` is pinned to `model: {pin}` (`agent_docs::agent::PINS`), the \
                 alias and not a full id, so it follows the latest model; change who \
                 runs it in that table, with the doctrine, not here"
            ),
        )
    })
}

#[cfg(test)]
#[path = "agent_tests.rs"]
mod tests;
