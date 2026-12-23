// The messages in Traditional Chinese, made by `npm run i18n:hant`. This file
// is part of two crates: the macro looks messages up while compiling, the
// library those picked while running.

/// Simplified and Traditional text of every message that differs.
pub fn parse() -> impl Iterator<Item = (String, String)> {
    include_str!("../zh-hant.tsv").lines().filter_map(|line| {
        let (zh, hant) = line.split_once('\t')?;
        Some((unescape(zh), unescape(hant)))
    })
}

fn unescape(cell: &str) -> String {
    let mut out = String::with_capacity(cell.len());
    let mut chars = cell.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some(other) => out.push(other),
                None => {}
            },
            c => out.push(c),
        }
    }
    out
}
