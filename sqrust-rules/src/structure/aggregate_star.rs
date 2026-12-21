use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

/// Flag aggregate functions other than COUNT that use `*` as their argument
/// (e.g., `SUM(*)`, `AVG(*)`, `MIN(*)`, `MAX(*)`). Only `COUNT(*)` is valid
/// SQL; using `*` with other aggregates is almost always a typo or logic error.
pub struct AggregateStar;

/// Aggregate function names that must NOT use `*`.
/// All lowercase for case-insensitive matching.
const FLAGGED_AGGREGATES: &[&str] = &[
    "sum", "avg", "min", "max", "stddev", "stddev_pop", "stddev_samp", "variance", "var_pop",
    "var_samp", "median",
];

impl Rule for AggregateStar {
    fn name(&self) -> &'static str {
        "Structure/AggregateStar"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_violations(&ctx.source, ctx.skip_map(), self.name())
    }
}

fn find_violations(source: &str, skip: &SkipMap, rule_name: &'static str) -> Vec<Diagnostic> {
    let bytes = source.as_bytes();
    let len = bytes.len();

    if len == 0 {
        return Vec::new();
    }

    let mut diags = Vec::new();
    let mut line: usize = 1;
    let mut line_start: usize = 0;
    let mut i = 0;

    while i < len {
        if bytes[i] == b'\n' {
            line += 1;
            line_start = i + 1;
            i += 1;
            continue;
        }

        if skip[i] {
            i += 1;
            continue;
        }

        // Try to match each flagged aggregate starting at position i.
        let mut matched = false;
        for &func in FLAGGED_AGGREGATES {
            let flen = func.len();
            if i + flen + 2 > len {
                // Need at least funcname + "(*)"
                continue;
            }

            // Word-boundary before the function name.
            let before_ok = i == 0 || !is_word_char(bytes[i - 1]);
            if !before_ok {
                continue;
            }

            // Match function name (case-insensitive).
            let name_matches = bytes[i..i + flen]
                .iter()
                .zip(func.bytes())
                .all(|(a, b)| a.eq_ignore_ascii_case(&b));
            if !name_matches {
                continue;
            }

            // Immediately after the name must be '(' (word-boundary + paren).
            let paren_pos = i + flen;
            if paren_pos >= len || bytes[paren_pos] != b'(' {
                continue;
            }

            // After '(' must be '*'.
            let star_pos = paren_pos + 1;
            if star_pos >= len || bytes[star_pos] != b'*' {
                continue;
            }

            // After '*' must be ')'.
            let close_pos = star_pos + 1;
            if close_pos >= len || bytes[close_pos] != b')' {
                continue;
            }

            // None of these positions should be in a skip region.
            if skip[paren_pos] || skip[star_pos] || skip[close_pos] {
                continue;
            }

            // Build the display name (preserve case from source).
            let display_name: String = bytes[i..i + flen]
                .iter()
                .map(|b| b.to_ascii_uppercase() as char)
                .collect();

            let col = i - line_start + 1;
            diags.push(Diagnostic {
                rule: rule_name,
                message: format!(
                    "{display_name}(*) is not valid SQL — only COUNT(*) supports wildcard \
                     argument; use {display_name}(column_name) instead"
                ),
                line,
                col,
            });

            // Advance past the matched pattern so we don't double-count.
            i = close_pos + 1;
            matched = true;
            break;
        }

        if !matched {
            i += 1;
        }
    }

    diags
}

#[inline]
fn is_word_char(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || ch == b'_'
}
