//! The sections a Markdown file offers a pointer: its headings, and the bold lead of a
//! paragraph or list item (`**Teleports.**`), the house's other way to title one.

use super::spans::fence;

/// Every heading and bold lead of `source`, normalised, outside fenced code.
pub fn anchors(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut fenced = false;
    for line in source.lines() {
        if fence(line) {
            fenced = !fenced;
        } else if !fenced {
            out.extend(heading(line).or_else(|| bold_lead(line)).map(normalise));
        }
    }
    out
}

fn heading(line: &str) -> Option<&str> {
    let text = line.trim_start().trim_start_matches('#');
    let level = line.trim_start().len() - text.len();
    let text = text
        .strip_prefix(' ')
        .filter(|_| (1..=6).contains(&level))?;
    Some(text.trim().trim_end_matches('#'))
}

fn bold_lead(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let line = ["- ", "* ", "+ "]
        .iter()
        .find_map(|m| line.strip_prefix(m))
        .or_else(|| numbered(line))
        .unwrap_or(line);
    let body = line.strip_prefix("**")?;
    Some(&body[..body.find("**")?])
}

/// The text after a numbered list's `12. `.
fn numbered(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
    (rest.len() < line.len()).then(|| rest.strip_prefix(". "))?
}

/// Case, code ticks, emphasis, curly apostrophes and a closing `.` or `:` aside.
fn normalise(text: &str) -> String {
    text.replace(['`', '*'], "")
        .replace('\u{2019}', "'")
        .trim()
        .trim_end_matches(['.', ':'])
        .trim()
        .to_lowercase()
}

/// Whether `section` names one of `anchors`: the whole of it, or its start up to the
/// punctuation that opens a subtitle or a note (`Teleports: ResetHistory (#…)`).
pub fn offers(anchors: &[String], section: &str) -> bool {
    let section = normalise(section);
    anchors.iter().any(|a| {
        a.strip_prefix(&section).is_some_and(|rest| {
            let rest = rest.trim_start();
            rest.is_empty() || rest.starts_with([':', ',', '.', ';', '(', '—', '–'])
        })
    })
}

#[cfg(test)]
#[path = "anchors_tests.rs"]
mod tests;
