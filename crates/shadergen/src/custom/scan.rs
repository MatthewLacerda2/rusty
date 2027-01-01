use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Word,
    Number,
    /// `::`.
    Path,
    Sign(char),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub at: Range<usize>,
    pub line: usize,
}

/// What is wrong, and the author's line it is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub line: Option<usize>,
    pub why: String,
}

pub fn fault(line: usize, why: impl Into<String>) -> Fault {
    Fault {
        line: Some(line),
        why: why.into(),
    }
}

/// `code` with its comments blanked and every line kept.
pub fn uncommented(code: &str) -> Result<String, Fault> {
    let code = code.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(code.len());
    let (mut line, mut opened) = (1, 0);
    let (mut depth, mut to_end) = (0usize, false);
    let mut chars = code.chars().peekable();
    while let Some(c) = chars.next() {
        let next = chars.peek().copied();
        if c == '\n' {
            (line, to_end) = (line + 1, false);
            out.push('\n');
        } else if to_end {
            out.push(' ');
        } else if (c, next) == ('/', Some('*')) {
            if depth == 0 {
                opened = line;
            }
            depth += 1;
            chars.next();
            out.push_str("  ");
        } else if depth > 0 {
            if (c, next) == ('*', Some('/')) {
                depth -= 1;
                chars.next();
                out.push(' ');
            }
            out.push(' ');
        } else if (c, next) == ('/', Some('/')) {
            to_end = true;
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    match depth {
        0 => Ok(out),
        _ => Err(fault(opened, "a `/*` comment is never closed")),
    }
}

/// The tokens of comment-free WGSL.
pub fn tokens(code: &str) -> Result<Vec<Token>, Fault> {
    const SIGNS: &str = "()[]{}<>;:,.+-*/%&|^!~=@";
    let bytes = code.as_bytes();
    let (mut at, mut line) = (0, 1);
    let mut out = Vec::new();
    while let Some(&b) = bytes.get(at) {
        let start = at;
        let word = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
        at += 1;
        let kind = match b {
            b'\n' => {
                line += 1;
                continue;
            }
            b' ' | b'\t' => continue,
            b'0'..=b'9' => {
                at = number_end(bytes, at);
                Kind::Number
            }
            _ if word(&b) => {
                at += bytes[at..].iter().take_while(|b| word(b)).count();
                Kind::Word
            }
            b':' if bytes.get(at) == Some(&b':') => {
                at += 1;
                Kind::Path
            }
            _ if SIGNS.contains(char::from(b)) => Kind::Sign(char::from(b)),
            _ => {
                let odd = code[start..].chars().next().unwrap_or_default();
                return Err(fault(line, format!("{odd:?} is not WGSL")));
            }
        };
        let at = start..at;
        out.push(Token { kind, at, line });
    }
    Ok(out)
}

/// Past a literal's digits, point and suffix, and a decimal exponent's sign.
fn number_end(bytes: &[u8], mut at: usize) -> usize {
    let hex = matches!(bytes.get(at), Some(b'x' | b'X'));
    while let Some(&b) = bytes.get(at) {
        let exponent = matches!(bytes[at - 1], b'e' | b'E') && !hex;
        let signed = exponent && bytes.get(at + 1).is_some_and(u8::is_ascii_digit);
        if !(b.is_ascii_alphanumeric() || b == b'.' || (matches!(b, b'+' | b'-') && signed)) {
            break;
        }
        at += 1;
    }
    at
}
