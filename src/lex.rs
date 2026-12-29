//! Turns spec text into tokens. Newlines are not significant; `--` starts a comment.

use crate::ast::Diag;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    /// A number written without a point: its digits, of any length.
    Int(String),
    /// A number written with a point: its digits as written, so that it can
    /// become a number of either precision in one rounding.
    Real(String),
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
    /// A number written with a point that is too large for any Real.
    RealTooLarge,
}

pub struct Failure {
    pub problem: Problem,
    /// The number of characters before the place it happened.
    pub at: usize,
    pub line: usize,
    pub msg: String,
}

// Longer symbols first, so `->` is not read as `-` then `>`.
const SYMS: [&str; 23] = [
    "->", "==", "!=", "<=", ">=", "++", "..", ".", "(", ")", "[", "]", ",", ":", "=", "<", ">", "+", "-", "*", "/", "%", "|",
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
            // A dot only continues the number when a digit follows, so `1..20` stays a
            // range and `1.a` is an Integer, a dot and a name.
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
                match text.parse::<f64>() {
                    Ok(x) if x.is_finite() => Tok::Real(text),
                    _ => fail!(Problem::RealTooLarge, start, "{text} is too large to be a Real"),
                }
            } else {
                Tok::Int(text)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<Tok> {
        let (found, failure) = scan(src, 1);
        assert!(failure.is_none(), "{src:?} does not tokenize");
        found.into_iter().map(|t| t.tok).collect()
    }

    fn int(s: &str) -> Tok {
        Tok::Int(s.to_string())
    }

    fn name(s: &str) -> Tok {
        Tok::Ident(s.to_string())
    }

    /// A dot is a symbol unless it sits between two digits of one number.
    #[test]
    fn a_dot_is_a_symbol_except_inside_a_float() {
        assert_eq!(kinds("p.a"), [name("p"), Tok::Sym("."), name("a")]);
        assert_eq!(kinds("p . a"), [name("p"), Tok::Sym("."), name("a")]);
        assert_eq!(kinds("1.5"), [Tok::Real("1.5".to_string())]);
        assert_eq!(kinds("1..5"), [int("1"), Tok::Sym(".."), int("5")]);
        assert_eq!(kinds("p.a..5"), [name("p"), Tok::Sym("."), name("a"), Tok::Sym(".."), int("5")]);
        assert_eq!(kinds("a...n"), [name("a"), Tok::Sym(".."), Tok::Sym("."), name("n")]);
        assert_eq!(kinds("p.x1.5"), [name("p"), Tok::Sym("."), name("x1"), Tok::Sym("."), int("5")]);
        assert_eq!(kinds("1.a"), [int("1"), Tok::Sym("."), name("a")]);
        assert_eq!(kinds("1."), [int("1"), Tok::Sym(".")]);
        assert_eq!(kinds(".5"), [Tok::Sym("."), int("5")]);
        assert_eq!(kinds("1.0.1"), [Tok::Real("1.0".to_string()), Tok::Sym("."), int("1")]);
    }

    /// An underscore on its own is still a name to the tokenizer.
    #[test]
    fn an_underscore_is_a_name_token() {
        assert_eq!(kinds("_ _k"), [name("_"), name("_k")]);
    }

    /// A number keeps its digits, however many, so nothing is rounded here.
    #[test]
    fn a_number_keeps_the_digits_it_was_written_with() {
        assert_eq!(kinds("340282366920938463463374607431768211456"), [int("340282366920938463463374607431768211456")]);
        assert_eq!(kinds("007 1.0000000596046447753906251"), [int("007"), Tok::Real("1.0000000596046447753906251".to_string())]);
        let long = format!("1{}.0", "0".repeat(400));
        let (_, failure) = scan(&long, 1);
        assert!(failure.is_some_and(|f| f.problem == Problem::RealTooLarge && f.at == 0));
        assert_eq!(kinds(&long[..401]).len(), 1, "an Integer of any length is a number");
        assert_eq!(kinds("a % b"), [name("a"), Tok::Sym("%"), name("b")]);
    }

    #[test]
    fn a_number_still_may_not_run_into_a_name() {
        let (_, failure) = scan("1.0a", 1);
        assert!(failure.is_some_and(|f| f.problem == Problem::Unexpected && f.at == 3));
    }
}
