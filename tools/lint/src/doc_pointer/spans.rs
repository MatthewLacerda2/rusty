//! A Markdown line's code spans and links, read as paths, verbs and *Sections*.

use std::collections::BTreeSet;

/// What makes a span a pattern, not a path.
const PLACEHOLDER: &[char] = &['<', '*', '{', '…', '$', '['];

/// A backtick fence's info string holds no backtick: a line opening on a code span is text.
pub fn fence(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("~~~")
        || line
            .strip_prefix("```")
            .is_some_and(|rest| !rest.trim_start_matches('`').contains('`'))
}

/// Each span with the byte offset past its closing run, as long as the opening one.
pub fn code_spans(line: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(open) = rest.find('`') {
        let ticks = run(&rest[open..]);
        let body = &rest[open + ticks..];
        let consumed = match close(body, ticks) {
            Some(end) => {
                let past = open + ticks + end + ticks;
                out.push((line.len() - rest.len() + past, body[..end].trim()));
                past
            }
            None => open + ticks,
        };
        rest = &rest[consumed..];
    }
    out
}

fn run(text: &str) -> usize {
    text.len() - text.trim_start_matches('`').len()
}

fn close(body: &str, ticks: usize) -> Option<usize> {
    let mut rest = body;
    while let Some(at) = rest.find('`') {
        let len = run(&rest[at..]);
        if len == ticks {
            return Some(body.len() - rest.len() + at);
        }
        rest = &rest[at + len..];
    }
    None
}

/// The span's first word when it starts at a top-level folder, less `:line`/`::symbol`.
pub fn path_of<'a>(code: &'a str, tops: &BTreeSet<String>) -> Option<&'a str> {
    let token = code.split_whitespace().next()?;
    if token.contains(PLACEHOLDER) || token.contains("...") {
        return None;
    }
    let (top, _) = token.split_once('/')?;
    if !tops.contains(top) {
        return None;
    }
    let token = token.split("::").next().unwrap_or(token);
    let token = match token.split_once(':') {
        Some((path, line)) if line.starts_with(|c: char| c.is_ascii_digit()) => path,
        _ => token,
    };
    Some(token.trim_end_matches(['.', ',', ';', ')']))
}

pub fn verb_of(code: &str) -> Option<&str> {
    let mut words = code.strip_prefix("make ")?.split_whitespace();
    let verb = words.find(|w| !w.contains('='))?;
    let named = verb.starts_with(|c: char| c.is_ascii_lowercase())
        && verb
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    named.then_some(verb)
}

/// `(file, section)` for each `.md` file, backticked or linked, on `line`, then
/// `, *Section*`, read on into `next`, the paragraph's next line, when it wraps.
pub fn sections(line: &str, next: Option<&str>) -> Vec<(String, String)> {
    let text = match next {
        Some(next) => format!("{line} {}", next.trim_start()),
        None => line.to_string(),
    };
    let mut pointers: Vec<(usize, &str)> = code_spans(&text)
        .into_iter()
        .filter(|(_, code)| code.ends_with(".md") && !code.contains(char::is_whitespace))
        .collect();
    pointers.extend(links(&text));
    pointers
        .into_iter()
        .filter(|(past, _)| *past <= line.len())
        .filter_map(|(past, file)| Some((file.into(), italic_after(&text[past..])?.into())))
        .collect()
}

fn links(line: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(at) = rest.find("](") {
        let target = &rest[at + 2..];
        let Some(end) = target.find(')') else { break };
        let file = target[..end].split('#').next().unwrap_or("");
        let past = at + 2 + end + 1;
        if file.ends_with(".md") && !file.contains("://") {
            out.push((line.len() - rest.len() + past, file));
        }
        rest = &rest[past..];
    }
    out
}

fn italic_after(text: &str) -> Option<&str> {
    let text = text.strip_prefix(',').unwrap_or(text);
    let body = text.strip_prefix(char::is_whitespace)?.trim_start();
    let body = body
        .strip_prefix('*')
        .filter(|b| !b.starts_with(['*', ' ']))?;
    let section = &body[..body.find('*')?];
    (!section.trim().is_empty()).then_some(section.trim())
}

#[cfg(test)]
#[path = "spans_tests.rs"]
mod tests;
