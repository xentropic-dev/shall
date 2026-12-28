//! Reads the Markdown file: spec blocks, headings, example tables, open
//! questions and the names mentioned in prose.

use crate::ast::Diag;

pub struct Table {
    pub requirement: String,
    pub line: usize,
    pub header: Vec<String>,
    pub rows: Vec<(usize, Vec<String>)>,
}

pub struct Doc {
    /// Only the contents of spec blocks, on the same lines as in the file.
    pub source: String,
    /// Only the contents of python blocks, on the same lines as in the file.
    pub python: String,
    pub blocks: usize,
    /// The opening and closing fence lines of each spec block.
    pub spec_blocks: Vec<(usize, usize)>,
    pub headings: Vec<(usize, String)>,
    pub tables: Vec<Table>,
    pub open: Vec<(usize, String)>,
    /// Single identifiers written in backticks in prose.
    pub mentions: Vec<(usize, String)>,
}

impl Doc {
    /// The heading path a line sits under, such as "Slam › Distance".
    pub fn section(&self, line: usize) -> &str {
        self.headings
            .iter()
            .rev()
            .find(|(l, _)| *l <= line)
            .map(|(_, path)| path.as_str())
            .unwrap_or("")
    }
}

fn is_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn cells(row: &str) -> Vec<String> {
    let row = row.trim();
    let row = row.strip_prefix('|').unwrap_or(row);
    let row = row.strip_suffix('|').unwrap_or(row);
    row.split('|').map(|c| c.trim().to_string()).collect()
}

fn is_separator(cells: &[String]) -> bool {
    cells.iter().all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':'))
}

/// Finds `name` code spans holding a single identifier.
fn mentions_in(line: &str, number: usize, out: &mut Vec<(usize, String)>) {
    let c: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i] != '`' {
            i += 1;
            continue;
        }
        let mut run = 0;
        while i + run < c.len() && c[i + run] == '`' {
            run += 1;
        }
        let start = i + run;
        // Look for a closing run of the same length.
        let mut j = start;
        let mut end = None;
        while j < c.len() {
            if c[j] == '`' {
                let mut r = 0;
                while j + r < c.len() && c[j + r] == '`' {
                    r += 1;
                }
                if r == run {
                    end = Some(j);
                    break;
                }
                j += r;
            } else {
                j += 1;
            }
        }
        let Some(end) = end else { return };
        let inner: String = c[start..end].iter().collect();
        if run == 1 && is_identifier(&inner) {
            out.push((number, inner));
        }
        i = end + run;
    }
}

pub fn read(text: &str) -> Result<Doc, Diag> {
    let mut doc = Doc {
        source: String::new(),
        python: String::new(),
        blocks: 0,
        spec_blocks: Vec::new(),
        headings: Vec::new(),
        tables: Vec::new(),
        open: Vec::new(),
        mentions: Vec::new(),
    };
    // (marker character, marker length, what the block holds, opening line)
    let mut fence: Option<(char, usize, &str, usize)> = None;
    let mut stack: Vec<(usize, String)> = Vec::new();
    let mut examples_for: Option<String> = None;
    let mut table: Option<Table> = None;

    for (idx, raw) in text.lines().enumerate() {
        let number = idx + 1;
        let t = raw.trim_start();

        if let Some((marker, len, holds, opened)) = fence {
            let run = t.chars().take_while(|c| *c == marker).count();
            if run >= len && t[run..].trim().is_empty() {
                if holds == "spec" {
                    doc.spec_blocks.push((opened, number));
                }
                fence = None;
            } else if holds == "spec" {
                doc.source.push_str(raw);
            } else if holds == "python" {
                doc.python.push_str(raw);
            }
            doc.source.push('\n');
            doc.python.push('\n');
            continue;
        }
        doc.source.push('\n');
        doc.python.push('\n');

        if t.starts_with("```") || t.starts_with("~~~") {
            let marker = t.chars().next().unwrap();
            let len = t.chars().take_while(|c| *c == marker).count();
            let info = t[len..].trim();
            let holds = match info.split_whitespace().next() {
                Some("spec") => "spec",
                Some("python") => "python",
                _ => "",
            };
            if holds == "spec" {
                doc.blocks += 1;
            }
            fence = Some((marker, len, holds, number));
            if let Some(done) = table.take() {
                doc.tables.push(done);
            }
            continue;
        }

        let hashes = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            let title = t[hashes..].trim().trim_end_matches('#').trim().to_string();
            while matches!(stack.last(), Some((level, _)) if *level >= hashes) {
                stack.pop();
            }
            examples_for = title
                .to_lowercase()
                .starts_with("examples:")
                .then(|| title["examples:".len()..].trim().trim_matches('`').to_string());
            stack.push((hashes, title.replace('`', "")));
            let path: Vec<&str> = stack.iter().map(|(_, s)| s.as_str()).collect();
            doc.headings.push((number, path.join(" › ")));
        }

        for bullet in ["- [ ] ", "* [ ] ", "+ [ ] "] {
            if let Some(question) = t.strip_prefix(bullet) {
                doc.open.push((number, question.trim().to_string()));
            }
        }

        match (&examples_for, t.starts_with('|')) {
            (Some(requirement), true) => {
                let row = cells(t);
                match &mut table {
                    None => {
                        table = Some(Table {
                            requirement: requirement.clone(),
                            line: number,
                            header: row,
                            rows: Vec::new(),
                        })
                    }
                    Some(tbl) if is_separator(&row) && tbl.rows.is_empty() => {}
                    Some(tbl) => tbl.rows.push((number, row)),
                }
            }
            _ => {
                if let Some(done) = table.take() {
                    doc.tables.push(done);
                }
            }
        }

        mentions_in(raw, number, &mut doc.mentions);
    }

    if let Some((_, _, _, opened)) = fence {
        return Err(Diag::new(opened, "this code block is never closed"));
    }
    if let Some(done) = table.take() {
        doc.tables.push(done);
    }
    Ok(doc)
}
