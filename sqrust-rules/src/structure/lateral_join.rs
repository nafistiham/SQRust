use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

/// Flag `LATERAL` keyword in FROM clauses. LATERAL joins/subqueries are not
/// universally supported — they work in PostgreSQL and MySQL 8.0+ but are not
/// supported in SQL Server or older databases.
pub struct LateralJoin;

impl Rule for LateralJoin {
    fn name(&self) -> &'static str {
        "Structure/LateralJoin"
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

    let keyword = b"LATERAL";
    let kw_len = keyword.len();
    let mut diags = Vec::new();
    let mut i = 0;

    while i + kw_len <= len {
        if skip[i] {
            i += 1;
            continue;
        }

        // Word boundary before.
        let before_ok = i == 0 || !is_word_char(bytes[i - 1]);
        if !before_ok {
            i += 1;
            continue;
        }

        // Match LATERAL (case-insensitive).
        let matches = bytes[i..i + kw_len]
            .iter()
            .zip(keyword.iter())
            .all(|(a, b)| a.eq_ignore_ascii_case(b));

        if !matches {
            i += 1;
            continue;
        }

        // Ensure none of those bytes are skipped.
        if (i..i + kw_len).any(|k| skip[k]) {
            i += 1;
            continue;
        }

        // Word boundary after.
        let after = i + kw_len;
        let after_ok = after >= len || !is_word_char(bytes[after]);

        if after_ok {
            let (line, col) = offset_to_line_col(source, i);
            diags.push(Diagnostic {
                rule: rule_name,
                message: "LATERAL join is not supported in all databases (unsupported in SQL Server); verify dialect compatibility".to_string(),
                line,
                col,
            });
            i = after;
        } else {
            i += 1;
        }
    }

    diags
}

#[inline]
fn is_word_char(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || ch == b'_'
}

/// Converts a byte offset to a 1-indexed (line, col) pair.
fn offset_to_line_col(source: &str, offset: usize) -> (usize, usize) {
    let before = &source[..offset];
    let line = before.chars().filter(|&c| c == '\n').count() + 1;
    let col = before.rfind('\n').map(|p| offset - p - 1).unwrap_or(offset) + 1;
    (line, col)
}
