use std::collections::{BTreeMap, BTreeSet};

use super::scan::{fault, tokens, uncommented, Fault, Kind, Token};
use super::{limits, SCENE_BEHIND};

pub const ENTRY: &str = "custom";
/// The module an author may name by path: what the curated blocks read a map with.
const MAPPING: &str = "mapping";

pub struct Source {
    text: String,
    tokens: Vec<Token>,
    declared: BTreeSet<String>,
    fields: BTreeSet<usize>,
    /// The recipe's params in the order `custom` takes them.
    pub args: Vec<String>,
}

impl Source {
    /// `params` is each declared param's lane count.
    pub fn parse(code: &str, params: &BTreeMap<&str, usize>) -> Result<Self, Fault> {
        limits::size(code)?;
        let text = uncommented(code)?;
        let tokens = tokens(&text)?;
        limits::shape(&text, &tokens)?;
        let mut source = Self {
            text,
            tokens,
            declared: BTreeSet::new(),
            fields: BTreeSet::new(),
            args: Vec::new(),
        };
        source.refuse()?;
        source.declare();
        if let Some(t) = source
            .tokens
            .iter()
            .find(|t| source.word(t) == Some(SCENE_BEHIND))
        {
            if source.declared.contains(SCENE_BEHIND) {
                let why = format!("`{SCENE_BEHIND}` is the engine's: name yours otherwise");
                return Err(fault(t.line, why));
            }
        }
        source.args = source.signature(params)?;
        Ok(source)
    }

    fn word(&self, t: &Token) -> Option<&str> {
        (t.kind == Kind::Word).then(|| &self.text[t.at.clone()])
    }

    fn word_at(&self, i: usize) -> Option<&str> {
        self.word(self.tokens.get(i)?)
    }

    fn sign_at(&self, i: usize) -> Option<char> {
        match self.tokens.get(i)?.kind {
            Kind::Sign(c) => Some(c),
            _ => None,
        }
    }

    pub fn names(&self, name: &str) -> bool {
        !self.declared.contains(name)
            && (0..self.tokens.len()).any(|i| self.word_at(i) == Some(name) && !self.is_member(i))
    }

    pub fn reads_field(&self, name: &str) -> bool {
        (0..self.tokens.len()).any(|i| self.word_at(i) == Some(name) && self.is_member(i))
    }

    fn is_member(&self, i: usize) -> bool {
        i > 0 && self.sign_at(i - 1) == Some('.')
    }

    fn refuse(&self) -> Result<(), Fault> {
        const OWN: &str = "a custom block has no bindings or entry points of its own";
        let mut depth = 0usize;
        for (i, t) in self.tokens.iter().enumerate() {
            let next = self.word_at(i + 1);
            match (t.kind, self.word(t)) {
                (Kind::Sign('{'), _) => depth += 1,
                (Kind::Sign('}'), _) => depth = depth.saturating_sub(1),
                (Kind::Sign('@'), _) if next != Some("must_use") => {
                    let what = next.unwrap_or_default();
                    return Err(fault(t.line, format!("`@{what}`: {OWN}")));
                }
                (Kind::Path, _) if i == 0 || self.word_at(i - 1) != Some(MAPPING) => {
                    let why = "only the engine's `mapping::` can be named by path";
                    return Err(fault(t.line, why));
                }
                (_, Some(word @ ("override" | "enable" | "requires" | "diagnostic"))) => {
                    let why = format!("`{word}` belongs to a whole module, not to a custom block");
                    return Err(fault(t.line, why));
                }
                (_, Some("var")) if depth == 0 => {
                    let private =
                        self.sign_at(i + 1) == Some('<') && self.word_at(i + 2) == Some("private");
                    if !private {
                        let why = format!("a `var` outside a function must be `<private>`: {OWN}");
                        return Err(fault(t.line, why));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn declare(&mut self) {
        let mut found = Vec::new();
        for i in 0..self.tokens.len() {
            let Some(word) = self.word_at(i).filter(|_| !self.is_member(i)) else {
                continue;
            };
            match word {
                "fn" => {
                    found.push(i + 1);
                    let inside = self.inside(i + 2, ('(', ')'));
                    found.extend(inside.filter(|&p| self.sign_at(p + 1) == Some(':')));
                }
                "struct" => {
                    found.push(i + 1);
                    let inside = self.inside(i + 2, ('{', '}'));
                    let fields = inside.filter(|&p| self.sign_at(p + 1) == Some(':'));
                    self.fields.extend(fields.collect::<Vec<_>>());
                }
                "let" | "const" | "alias" => found.push(i + 1),
                "var" => found.push(self.inside(i + 1, ('<', '>')).end.max(i) + 1),
                _ => {}
            }
        }
        let names = found.into_iter().filter_map(|i| self.word_at(i));
        self.declared = names.map(str::to_owned).collect();
    }

    /// The tokens between the pair opening at `open`; none, ending before `open`, without one.
    fn inside(&self, open: usize, (from, to): (char, char)) -> std::ops::Range<usize> {
        if self.sign_at(open) != Some(from) {
            return open..open.saturating_sub(1);
        }
        let mut depth = 0usize;
        for i in open..self.tokens.len() {
            match self.sign_at(i) {
                Some(c) if c == from => depth += 1,
                Some(c) if c == to => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return open + 1..i;
            }
        }
        open + 1..self.tokens.len()
    }

    fn signature(&self, params: &BTreeMap<&str, usize>) -> Result<Vec<String>, Fault> {
        let named: String = (params.iter())
            .map(|(name, lanes)| format!(", {name}: {}", types(*lanes)[0]))
            .collect();
        let want = format!("fn {ENTRY}(c: vec4<f32>, in: VertexOutput{named}) -> vec4<f32>");
        let entry =
            |&i: &usize| self.word_at(i) == Some("fn") && self.word_at(i + 1) == Some(ENTRY);
        let Some(at) = (0..self.tokens.len()).find(entry) else {
            let why = format!("it has no `{ENTRY}` function; declare `{want}`");
            return Err(Fault { line: None, why });
        };
        let wrong = |why: String| {
            let line = self.tokens[at].line;
            Err(fault(
                line,
                format!("{why}; declare `{want}`, its params in any order"),
            ))
        };
        let list = self.inside(at + 2, ('(', ')'));
        let returned = self.text_of(list.end + 1..list.end + 8);
        let returns = |t: &&str| returned.starts_with(&format!("->{t}{{"));
        if !types(4).iter().any(|t| returns(&t)) {
            return wrong(format!("`{ENTRY}` returns no `vec4<f32>`"));
        }
        let taken = self.params_in(list);
        let mut taken = taken.iter().map(|(name, ty)| (name.as_str(), ty.as_str()));
        let colour = taken.next().is_some_and(|(_, ty)| types(4).contains(&ty));
        if !colour || taken.next().is_none_or(|(_, ty)| ty != "VertexOutput") {
            return wrong(format!("`{ENTRY}` takes the colour, then the fragment"));
        }
        let taken: Vec<(&str, &str)> = taken.collect();
        for (i, &(name, ty)) in taken.iter().enumerate() {
            match params.get(name) {
                None => return wrong(format!("the recipe declares no param `{name}`")),
                Some(lanes) if !types(*lanes).contains(&ty) => {
                    return wrong(format!("param `{name}` is a `{}`", types(*lanes)[0]));
                }
                Some(_) if taken[..i].iter().any(|(n, _)| *n == name) => {
                    return wrong(format!("`{ENTRY}` takes `{name}` twice"));
                }
                Some(_) => {}
            }
        }
        if let Some(name) = params.keys().find(|p| taken.iter().all(|(n, _)| n != *p)) {
            return wrong(format!("`{ENTRY}` does not take the param `{name}`"));
        }
        Ok(taken.into_iter().map(|(name, _)| name.to_owned()).collect())
    }

    fn params_in(&self, list: std::ops::Range<usize>) -> Vec<(String, String)> {
        let mut depth = 0usize;
        let mut cuts = vec![list.start];
        for i in list.clone() {
            match self.sign_at(i) {
                Some('<') => depth += 1,
                Some('>') => depth = depth.saturating_sub(1),
                Some(',') if depth == 0 => cuts.push(i + 1),
                _ => {}
            }
        }
        cuts.push(list.end + 1);
        let each = cuts.windows(2).filter(|w| w[0] < list.end);
        each.map(|w| {
            let name = self.word_at(w[0]).unwrap_or_default().to_owned();
            (name, self.text_of(w[0] + 2..w[1] - 1))
        })
        .collect()
    }

    fn text_of(&self, range: std::ops::Range<usize>) -> String {
        let tokens = self.tokens.iter().take(range.end).skip(range.start);
        tokens.map(|t| &self.text[t.at.clone()]).collect()
    }

    /// The code with every name it declares behind `prefix`, line for line, and `scene_behind`
    /// calling `behind`.
    pub fn renamed(&self, prefix: &str, behind: &str, imported: &BTreeSet<&str>) -> String {
        // `naga_oil` writes an imported name out in a declaration, and not after a `.`.
        let fields = self.fields.iter().filter_map(|&i| self.word_at(i));
        let clashing: BTreeSet<&str> = fields.filter(|f| imported.contains(f)).collect();
        let mut out = String::with_capacity(self.text.len() * 2);
        let mut from = 0;
        for (i, t) in self.tokens.iter().enumerate() {
            out.push_str(&self.text[from..t.at.start]);
            from = t.at.start;
            let Some(word) = self.word(t) else { continue };
            let field = self.fields.contains(&i) || self.is_member(i);
            if field && clashing.contains(word) {
                out.push_str(prefix);
            }
            let kept = self.fields.contains(&i)
                || (i > 0 && matches!(self.sign_at(i - 1), Some('.' | '@')))
                || [i.checked_sub(1), Some(i + 1)]
                    .into_iter()
                    .flatten()
                    .any(|n| self.tokens.get(n).is_some_and(|t| t.kind == Kind::Path));
            if kept {
                continue;
            }
            if self.declared.contains(word) {
                out.push_str(prefix);
            } else if word == SCENE_BEHIND {
                out.push_str(behind);
                from = t.at.end;
            }
        }
        out.push_str(&self.text[from..]);
        out
    }
}

fn types(lanes: usize) -> [&'static str; 2] {
    match lanes {
        2 => ["vec2<f32>", "vec2f"],
        3 => ["vec3<f32>", "vec3f"],
        4 => ["vec4<f32>", "vec4f"],
        _ => ["f32", "f32"],
    }
}
