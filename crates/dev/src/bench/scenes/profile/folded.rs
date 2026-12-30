use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

pub const TOP: usize = 40;

pub type Ranked = Vec<(String, u64)>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folded(pub BTreeMap<String, u64>);

impl Folded {
    pub fn add(&mut self, frames: &[String], count: u64) {
        if frames.is_empty() || count == 0 {
            return;
        }
        // A `;` inside a name would split it: folded stacks have no escape.
        let clean: Vec<String> = frames.iter().map(|f| f.replace(';', ",")).collect();
        *self.0.entry(clean.join(";")).or_default() += count;
    }

    pub fn merge(&mut self, other: Folded) {
        for (stack, n) in other.0 {
            *self.0.entry(stack).or_default() += n;
        }
    }

    pub fn samples(&self) -> u64 {
        self.0.values().sum()
    }

    /// Each function's samples as the one running.
    pub fn own(&self) -> BTreeMap<&str, u64> {
        let mut own = BTreeMap::new();
        for (stack, &n) in &self.0 {
            let leaf = stack.rsplit(';').next().unwrap_or(stack);
            *own.entry(leaf).or_default() += n;
        }
        own
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        for (stack, n) in &self.0 {
            let _ = writeln!(out, "{stack} {n}");
        }
        out
    }

    pub fn tops(&self) -> (Ranked, Ranked) {
        let mut total: BTreeMap<&str, u64> = BTreeMap::new();
        for (stack, &n) in &self.0 {
            let frames: Vec<&str> = stack.split(';').collect();
            // A set: a recursive function counts once a sample in total time.
            for f in frames.into_iter().collect::<BTreeSet<_>>() {
                *total.entry(f).or_default() += n;
            }
        }
        (ranked(self.own()), ranked(total))
    }

    pub fn tables(&self, head: &str) -> String {
        let samples = self.samples().max(1) as f64;
        let (own, total) = self.tops();
        let mut out = format!("{head}\n");
        for (title, rows) in [("self", own), ("total", total)] {
            let _ = writeln!(
                out,
                "\nby {title} time (top {TOP}):\n{:>7} {:>9}  function",
                "%", "samples"
            );
            for (name, n) in rows {
                let _ = writeln!(out, "{:>6.2}% {n:>9}  {name}", n as f64 / samples * 100.0);
            }
        }
        out
    }
}

fn ranked(counts: BTreeMap<&str, u64>) -> Ranked {
    let mut rows: Vec<(String, u64)> = counts
        .into_iter()
        .map(|(k, n)| (k.to_string(), n))
        .collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    rows.truncate(TOP);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(s: &str) -> Vec<String> {
        s.split(';').map(String::from).collect()
    }

    #[test]
    fn self_counts_the_leaf_and_total_counts_each_function_once_per_sample() {
        let mut f = Folded::default();
        f.add(&frames("main;frame;draw"), 3);
        f.add(&frames("main;frame;step"), 1);
        f.add(&frames("main;frame;draw"), 1);
        f.add(&frames("main;walk;walk"), 2);
        let (own, total) = f.tops();
        assert_eq!(own[0], ("draw".to_string(), 4));
        assert_eq!(own[1], ("walk".to_string(), 2));
        assert_eq!(total[0], ("main".to_string(), 7));
        assert!(total.contains(&("walk".to_string(), 2)), "{total:?}");
        assert_eq!(f.samples(), 7);
        assert!(f.text().contains("main;frame;draw 4\n"), "{}", f.text());
        let text = f.tables("profile");
        assert!(text.contains("by self time") && text.contains("by total time"));
        assert!(text.contains(" 57.14%         4  draw"), "{text}");
    }
}
