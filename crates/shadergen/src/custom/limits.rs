//! What keeps an author's code from exhausting the stack or the memory of whoever compiles it: the
//! WGSL front end and the drivers walk it recursively, and no error comes back from either.

use naga::valid::ModuleInfo;
use naga::{AddressSpace, Module, TypeInner};

use super::scan::{fault, Fault, Kind, Token};

const BYTES: usize = 64 * 1024;
const NESTED: usize = 48;
/// Tokens with no `;`, `,` or brace between them: one expression's depth.
const RUN: usize = 512;
const DECLARED: usize = 256;
const ELSE_IFS: usize = 64;
/// WGSL's own limit on a function's variables and on the private ones.
const VARIABLES: u64 = 8192;

pub fn size(code: &str) -> Result<(), Fault> {
    if code.len() <= BYTES {
        return Ok(());
    }
    let why = format!("the code is over {} KiB", BYTES / 1024);
    Err(Fault { line: None, why })
}

pub fn shape(text: &str, tokens: &[Token]) -> Result<(), Fault> {
    let mut open: Vec<char> = Vec::new();
    let (mut run, mut declared, mut else_ifs) = (0, 0, 0);
    for (i, t) in tokens.iter().enumerate() {
        run += 1;
        let word = |i: usize| tokens.get(i).map_or("", |t: &Token| &text[t.at.clone()]);
        match t.kind {
            Kind::Sign(c @ ('(' | '[' | '{')) => open.push(c),
            Kind::Sign(c @ (')' | ']' | '}')) => {
                let closes = open.pop().map(|o| match o {
                    '(' => ')',
                    '[' => ']',
                    _ => '}',
                });
                if closes != Some(c) {
                    return Err(fault(t.line, format!("`{c}` closes nothing")));
                }
            }
            Kind::Word if open.is_empty() => {
                declared += usize::from(matches!(
                    word(i),
                    "fn" | "struct" | "alias" | "const" | "var" | "const_assert"
                ));
            }
            Kind::Word => else_ifs += usize::from(word(i) == "else" && word(i + 1) == "if"),
            _ => {}
        }
        if matches!(t.kind, Kind::Sign(';' | ',' | '{' | '}')) {
            run = 0;
        }
        for (over, what) in [
            (open.len() > NESTED, "brackets nested deeper than"),
            (run > RUN, "an expression longer in tokens than"),
            (declared > DECLARED, "more declarations than"),
            (else_ifs > ELSE_IFS, "more `else if`s than"),
        ]
        .into_iter()
        .zip([NESTED, RUN, DECLARED, ELSE_IFS])
        .filter_map(|((over, what), most)| over.then_some((most, what)))
        {
            return Err(fault(t.line, format!("{what} {over}")));
        }
    }
    match (open.is_empty(), tokens.last()) {
        (false, Some(last)) => Err(fault(last.line, "a bracket is never closed")),
        _ => Ok(()),
    }
}

/// Whether what `prefix` names keeps to [`VARIABLES`], values it only computes included.
pub fn memory(module: &Module, info: &ModuleInfo, prefix: &str) -> Result<(), String> {
    let gctx = module.to_ctx();
    let bytes = |inner: &TypeInner| inner.try_size(gctx).map_or(u64::MAX, u64::from);
    let sized = |ty| bytes(&module.types[ty].inner);
    let named = |name: &Option<String>| name.as_ref().is_some_and(|n| n.starts_with(prefix));
    let over = |what: &str| Err(format!("{what} hold more than {VARIABLES} bytes"));
    let private = (module.global_variables.iter())
        .filter(|(_, g)| g.space == AddressSpace::Private && named(&g.name))
        .fold(0u64, |sum, (_, g)| sum.saturating_add(sized(g.ty)));
    if private > VARIABLES {
        return over("its private variables");
    }
    for (handle, f) in module.functions.iter().filter(|(_, f)| named(&f.name)) {
        let locals = f.local_variables.iter();
        let locals = locals.fold(0u64, |sum, (_, v)| sum.saturating_add(sized(v.ty)));
        let of =
            |e: naga::Handle<naga::Expression>| bytes(info[handle][e].ty.inner_with(&module.types));
        let widest = f.expressions.iter().map(|(e, _)| of(e)).max();
        if locals.max(widest.unwrap_or(0)) > VARIABLES {
            let name = f.name.as_deref().unwrap_or_default();
            return over(&format!("the variables of `{name}`"));
        }
    }
    Ok(())
}
