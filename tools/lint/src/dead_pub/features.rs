use super::workspace::Deps;
use std::collections::BTreeMap;

/// What the root and every member ask of each dependency: the union of their `features`,
/// sorted, and whether any row turns `default-features` on. The folded manifest is one
/// crate, so it must ask for all of it at once.
pub fn asked(all: &[Deps]) -> BTreeMap<String, (Vec<String>, bool)> {
    let mut out: BTreeMap<String, (Vec<String>, bool)> = BTreeMap::new();
    let rows = all.iter().flat_map(|d| {
        let target = d.target.iter().map(|t| (&t.1, &t.2));
        d.normal
            .iter()
            .chain(&d.dev)
            .map(|e| (&e.0, &e.1))
            .chain(target)
    });
    for (name, row) in rows {
        let entry = out.entry(name.clone()).or_default();
        entry.0.extend(row_features(row));
        entry.1 |= row.replace(' ', "").contains("default-features=true");
    }
    for (features, _) in out.values_mut() {
        features.sort();
        features.dedup();
    }
    out
}

fn row_features(row: &str) -> Vec<String> {
    // `default-features` also contains the word, so look for the key on its own.
    let key = row
        .match_indices("features")
        .find(|(i, _)| !row[..*i].ends_with('-'));
    let Some(rest) = key.map(|(i, k)| &row[i + k.len()..]) else {
        return Vec::new();
    };
    let Some(list) = rest.split_once('[').and_then(|p| p.1.split_once(']')) else {
        return Vec::new();
    };
    list.0
        .split('"')
        .skip(1)
        .step_by(2)
        .map(String::from)
        .collect()
}
