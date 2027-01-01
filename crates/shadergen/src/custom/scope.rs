//! Which of the author's words are names the author declared, by WGSL's scopes: a local named
//! like a function shadows it only from the end of its own statement.

use std::collections::BTreeSet;

use super::source::Source;

#[derive(Default)]
struct Scope {
    names: BTreeSet<String>,
    /// A `for`'s own, which closes with its body.
    header: bool,
}

#[derive(Default)]
pub struct Names {
    /// The tokens naming what the author declared, declarations included.
    pub own: BTreeSet<usize>,
    /// The declarations of struct fields.
    pub fields: BTreeSet<usize>,
}

impl Names {
    pub fn of(source: &Source) -> Self {
        let mut names = Self::default();
        let module = names.module(source);
        names.resolve(source, module);
        names
    }

    /// Seen everywhere, above its declaration too.
    fn module(&mut self, source: &Source) -> Scope {
        let mut scope = Scope::default();
        let mut depth = 0usize;
        for i in 0..source.len() {
            match source.sign_at(i) {
                Some('{') => depth += 1,
                Some('}') => depth = depth.saturating_sub(1),
                _ => {}
            }
            let Some(word) = source.word_at(i).filter(|_| depth == 0) else {
                continue;
            };
            if word == "struct" {
                let inside = source.inside(i + 2, ('{', '}'));
                let fields = inside.filter(|&p| source.sign_at(p + 1) == Some(':'));
                self.fields.extend(fields);
            }
            let at = match word {
                "fn" | "struct" => Some(i + 1),
                _ => source.declared_by(i),
            };
            let name = at.and_then(|at| source.word_at(at));
            scope.names.extend(name.map(str::to_owned));
        }
        scope
    }

    fn resolve(&mut self, source: &Source, module: Scope) {
        let mut scopes = vec![module];
        // Declared, and not yet in scope: a function's parameters until its body opens, a
        // variable until its statement ends.
        let mut params = BTreeSet::new();
        let mut variable = None;
        for i in 0..source.len() {
            match source.sign_at(i) {
                Some('{') => scopes.push(Scope {
                    names: std::mem::take(&mut params),
                    header: false,
                }),
                Some('}') => {
                    scopes.pop();
                    if scopes.last().is_some_and(|s| s.header) {
                        scopes.pop();
                    }
                }
                Some(';') => {
                    if let Some(scope) = scopes.last_mut() {
                        scope.names.extend(variable.take());
                    }
                }
                _ => {}
            }
            let Some(word) = source.word_at(i) else {
                continue;
            };
            if source.is_member(i) || self.fields.contains(&i) {
                continue;
            }
            if word == "for" {
                scopes.push(Scope {
                    header: true,
                    ..Scope::default()
                });
            } else if word == "fn" {
                let inside = source.inside(i + 2, ('(', ')'));
                for at in inside.filter(|&p| source.sign_at(p + 1) == Some(':')) {
                    self.own.insert(at);
                    params.extend(source.word_at(at).map(str::to_owned));
                }
            } else if let Some(at) = source.declared_by(i) {
                self.own.insert(at);
                variable = source.word_at(at).map(str::to_owned);
            }
            if scopes.iter().any(|s| s.names.contains(word)) {
                self.own.insert(i);
            }
        }
    }
}
