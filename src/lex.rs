//! Turns spec text into tokens. Newlines are not significant; `--` starts a comment.

use crate::ast::Diag;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(i64),
    Float(f32),
    Str(String),
    Sym(&'static str),
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub line: usize,
    /// The number of characters before the token's first, and before the one after its last.
    pub start: usize,
    pub end: usize,
}

/// Why tokenizing stopped. docs/reqs/tokenizer.req.md says when each applies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    Unexpected,
    Unclosed,
    Escape,
    IntTooLarge,
    FloatTooLarge,
}

pub struct Failure {
    pub problem: Problem,
    /// The number of characters before the place it happened.
    pub at: usize,
    pub line: usize,
    pub msg: String,
}

// Longer symbols first, so `->` is not read as `-` then `>`.
const SYMS: [&str; 22] = [
    "->", "==", "!=", "<=", ">=", "++", "..", "(", ")", "[", "]", ",", ":", "=", "<", ">", "+", "-", "*", "/", "%", "|",
];

pub fn lex(src: &str, first_line: usize) -> Result<Vec<Token>, Diag> {
    let (mut tokens, failure) = scan(src, first_line);
    if let Some(f) = failure {
        return Err(Diag::new(f.line, f.msg));
    }
    let (line, end) = (tokens.last().map_or(first_line, |t| t.line), src.chars().count());
    let line = line.max(first_line + src.matches('\n').count());
    tokens.push(Token { tok: Tok::Eof, line, start: end, end });
    Ok(tokens)
}

/// The tokens of `src`, and why it stopped if it could not finish.
pub fn scan(src: &str, first_line: usize) -> (Vec<Token>, Option<Failure>) {
    let c: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut line = first_line;
    let mut out = Vec::new();
    let starts_name = |ch: char| ch.is_ascii_alphabetic() || ch == '_';
    macro_rules! fail {
        ($problem:expr, $at:expr, $($msg:tt)*) => {
            return (out, Some(Failure { problem: $problem, at: $at, line, msg: format!($($msg)*) }))
        };
    }

    'outer: while i < c.len() {
        let ch = c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '-' && c.get(i + 1) == Some(&'-') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        let start = i;
        if starts_name(ch) {
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            out.push(Token { tok: Tok::Ident(c[start..i].iter().collect()), line, start, end: i });
            continue;
        }
        if ch.is_ascii_digit() {
            while i < c.len() && c[i].is_ascii_digit() {
                i += 1;
            }
            // A dot only continues the number when a digit follows, so `1..20` stays a range.
            let is_float = i + 1 < c.len() && c[i] == '.' && c[i + 1].is_ascii_digit();
            if is_float {
                i += 1;
                while i < c.len() && c[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let text: String = c[start..i].iter().collect();
            // `10O` with a letter O is a typo, not ten followed by a name.
            if i < c.len() && starts_name(c[i]) {
                fail!(Problem::Unexpected, i, "the number {text} runs into `{}`; put a space or an operator between them", c[i]);
            }
            let tok = if is_float {
                match text.parse::<f32>() {
                    Ok(x) if x.is_finite() => Tok::Float(x),
                    _ => fail!(Problem::FloatTooLarge, start, "{text} is too large to be an f32"),
                }
            } else {
                match text.parse() {
                    Ok(n) => Tok::Int(n),
                    Err(_) => fail!(Problem::IntTooLarge, start, "integer {text} is too large"),
                }
            };
            out.push(Token { tok, line, start, end: i });
            continue;
        }
        if ch == '"' {
            i += 1;
            let mut s = String::new();
            loop {
                match c.get(i) {
                    None | Some('\n') => fail!(Problem::Unclosed, start, "text is missing its closing quote"),
                    Some('"') => break,
                    Some('\\') => {
                        i += 1;
                        match c.get(i) {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some('"') => s.push('"'),
                            Some('\\') => s.push('\\'),
                            _ => fail!(Problem::Escape, i - 1, "unknown escape in text; use \\\" \\\\ \\n or \\t"),
                        }
                    }
                    Some(other) => s.push(*other),
                }
                i += 1;
            }
            i += 1;
            out.push(Token { tok: Tok::Str(s), line, start, end: i });
            continue;
        }
        for sym in SYMS {
            let n = sym.chars().count();
            if i + n <= c.len() && c[i..i + n].iter().copied().eq(sym.chars()) {
                out.push(Token { tok: Tok::Sym(sym), line, start, end: i + n });
                i += n;
                continue 'outer;
            }
        }
        fail!(Problem::Unexpected, i, "unexpected character `{ch}`");
    }
    (out, None)
}
