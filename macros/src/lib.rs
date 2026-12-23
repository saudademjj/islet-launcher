//! `hant_format!`: `format!` with the Traditional Chinese form of the message.
//! `tr!` in the main crate uses it; nothing else should.
use std::collections::HashMap;
use std::sync::LazyLock;

use proc_macro::{Delimiter, Group, Literal, TokenStream, TokenTree};

mod table;

static TABLE: LazyLock<HashMap<String, String>> = LazyLock::new(|| table::parse().collect());

/// `hant_format!("中文 {x}", args…)`. A message missing from the table (one
/// just written, say) stays in Simplified Chinese; `npm test` reports it.
#[proc_macro]
pub fn hant_format(input: TokenStream) -> TokenStream {
    let mut tokens = input.into_iter();
    let Some(message) = tokens.next() else {
        return r#"compile_error!("hant_format! needs a message")"#.parse().unwrap();
    };
    let arguments = std::iter::once(translate(message)).chain(tokens).collect();
    let mut call: TokenStream = "::std::format!".parse().unwrap();
    call.extend([TokenTree::Group(Group::new(Delimiter::Parenthesis, arguments))]);
    call
}

fn translate(message: TokenTree) -> TokenTree {
    match message {
        // A literal passed on by another macro comes in an invisible group.
        TokenTree::Group(group) if group.delimiter() == Delimiter::None => {
            let mut inner = group.stream().into_iter();
            match (inner.next(), inner.next()) {
                (Some(only), None) => translate(only),
                _ => TokenTree::Group(group),
            }
        }
        TokenTree::Literal(literal) => {
            let hant = value(&literal.to_string()).and_then(|zh| TABLE.get(&zh));
            TokenTree::Literal(match hant {
                Some(hant) => {
                    // The span keeps `{name}` pointing at the caller's variable.
                    let mut translated = Literal::string(hant);
                    translated.set_span(literal.span());
                    translated
                }
                None => literal,
            })
        }
        other => other,
    }
}

/// What a string literal holds, as scripts/zh-hant.mjs works it out.
fn value(literal: &str) -> Option<String> {
    if let Some(raw) = literal.strip_prefix('r') {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        return raw.get(hashes + 1..raw.len() - hashes - 1).map(str::to_string);
    }
    let text = literal.strip_prefix('"')?.strip_suffix('"')?.replace("\r\n", "\n");
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            '0' => out.push('\0'),
            'x' => {
                let code: String = chars.by_ref().take(2).collect();
                out.push(u8::from_str_radix(&code, 16).ok()?.into());
            }
            'u' => {
                let code: String = chars.by_ref().skip(1).take_while(|c| *c != '}').filter(|c| *c != '_').collect();
                out.push(char::from_u32(u32::from_str_radix(&code, 16).ok()?)?);
            }
            '\n' => while chars.next_if(|c| c.is_whitespace()).is_some() {},
            other => out.push(other),
        }
    }
    Some(out)
}
