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
}

// Longer symbols first, so `->` is not read as `-` then `>`.
const SYMS: [&str; 21] = [
    "->", "==", "!=", "<=", ">=", "++", "..", "(", ")", "[", "]", ",", ":", "=", "<", ">", "+", "-", "*", "/", "%",
];

pub fn lex(src: &str, first_line: usize) -> Result<Vec<Token>, Diag> {
    let c: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut line = first_line;
    let mut out = Vec::new();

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
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            out.push(Token { tok: Tok::Ident(c[start..i].iter().collect()), line });
            continue;
        }
        if ch.is_ascii_digit() {
            let start = i;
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
            let tok = if is_float {
                Tok::Float(text.parse().map_err(|_| Diag::new(line, format!("bad number {text}")))?)
            } else {
                Tok::Int(
                    text.parse()
                        .map_err(|_| Diag::new(line, format!("integer {text} is too large")))?,
                )
            };
            out.push(Token { tok, line });
            continue;
        }
        if ch == '"' {
            i += 1;
            let mut s = String::new();
            loop {
                match c.get(i) {
                    None | Some('\n') => return Err(Diag::new(line, "text is missing its closing quote")),
                    Some('"') => break,
                    Some('\\') => {
                        i += 1;
                        match c.get(i) {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some('"') => s.push('"'),
                            Some('\\') => s.push('\\'),
                            _ => return Err(Diag::new(line, "unknown escape in text; use \\\" \\\\ \\n or \\t")),
                        }
                    }
                    Some(other) => s.push(*other),
                }
                i += 1;
            }
            i += 1;
            out.push(Token { tok: Tok::Str(s), line });
            continue;
        }
        for sym in SYMS {
            let n = sym.chars().count();
            if i + n <= c.len() && c[i..i + n].iter().copied().eq(sym.chars()) {
                out.push(Token { tok: Tok::Sym(sym), line });
                i += n;
                continue 'outer;
            }
        }
        return Err(Diag::new(line, format!("unexpected character `{ch}`")));
    }
    out.push(Token { tok: Tok::Eof, line });
    Ok(out)
}
