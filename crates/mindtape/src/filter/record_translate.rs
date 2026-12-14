//! The old-language words rewritten as Typst, outside string literals. Only
//! tests read this translator: the engine generates its Typst from the parsed
//! tree. Split out of `record.rs` for the file-size gate.

/// Rewrite the words a project writes into their Typst spelling, outside string
/// literals. The translator's own tests read this. The engine generates its
/// Typst from the parsed tree.
#[cfg(test)]
pub(crate) fn translate(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len() + 16);
    let (mut i, mut in_string, mut escaped) = (0, false, false);
    while let Some(&ch) = chars.get(i) {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        match ch {
            '"' => {
                in_string = true;
                out.push(ch);
                i += 1;
            }
            '&' | '|' if chars.get(i + 1) == Some(&ch) => {
                out.push_str(if ch == '&' { " and " } else { " or " });
                i += 2;
            }
            '!' if chars.get(i + 1) == Some(&'=') => {
                out.push_str("!=");
                i += 2;
            }
            '!' => {
                out.push_str("not ");
                i += 1;
            }
            c if is_ident_start(c) => {
                let start = i;
                while chars.get(i).is_some_and(|&next| is_ident_continue(next)) {
                    i += 1;
                }
                let token: String = chars
                    .get(start..i)
                    .map_or_else(String::new, |slice| slice.iter().collect());
                if is_nullary(&token)
                    && chars.get(i) == Some(&'(')
                    && chars.get(i + 1) == Some(&')')
                {
                    out.push_str(&token);
                    i += 2;
                } else {
                    out.push_str(map_name(&token));
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

#[cfg(test)]
fn is_nullary(name: &str) -> bool {
    matches!(name, "terminal" | "ready" | "blocked")
}

#[cfg(test)]
fn map_name(token: &str) -> &str {
    match token {
        "status.name" => "status",
        "status.date" => "status_date",
        "status.note" => "status_note",
        "status.index" => "status_index",
        other => other,
    }
}

#[cfg(test)]
fn is_ident_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}

#[cfg(test)]
fn is_ident_continue(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.')
}
