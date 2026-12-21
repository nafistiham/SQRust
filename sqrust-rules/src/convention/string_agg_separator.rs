use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct StringAggSeparator;

impl Rule for StringAggSeparator {
    fn name(&self) -> &'static str {
        "Convention/StringAggSeparator"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_violations(&ctx.source, ctx.skip_map(), self.name())
    }
}

/// Converts a byte offset in `source` to a 1-indexed (line, col) pair.
fn line_col(source: &str, offset: usize) -> (usize, usize) {
    let before = &source[..offset];
    let line = before.chars().filter(|&c| c == '\n').count() + 1;
    let col = before.rfind('\n').map(|p| offset - p - 1).unwrap_or(offset) + 1;
    (line, col)
}

fn find_violations(source: &str, skip: &SkipMap, rule_name: &'static str) -> Vec<Diagnostic> {
    let bytes = source.as_bytes();
    let len = bytes.len();

    if len == 0 {
        return Vec::new();
    }

    let mut diags = Vec::new();

    let group_concat_kw = b"GROUP_CONCAT";
    let group_concat_len = group_concat_kw.len();
    let listagg_kw = b"LISTAGG";
    let listagg_len = listagg_kw.len();

    let mut i = 0;
    while i < len {
        if skip.is_skipped(i) {
            i += 1;
            continue;
        }

        // Try to match GROUP_CONCAT
        if i + group_concat_len <= len {
            let before_ok = i == 0 || {
                let b = bytes[i - 1];
                !b.is_ascii_alphanumeric() && b != b'_'
            };
            if before_ok && bytes[i..i + group_concat_len].eq_ignore_ascii_case(group_concat_kw) {
                let after = i + group_concat_len;
                let after_ok = after >= len || {
                    let b = bytes[after];
                    !b.is_ascii_alphanumeric() && b != b'_'
                };
                if after_ok {
                    let (line, col) = line_col(source, i);
                    diags.push(Diagnostic {
                        rule: rule_name,
                        message: "GROUP_CONCAT() is MySQL-specific — use STRING_AGG(col, separator) for portable string aggregation (PostgreSQL, SQL Server, BigQuery)".to_string(),
                        line,
                        col,
                    });
                    i += group_concat_len;
                    continue;
                }
            }
        }

        // Try to match LISTAGG
        if i + listagg_len <= len {
            let before_ok = i == 0 || {
                let b = bytes[i - 1];
                !b.is_ascii_alphanumeric() && b != b'_'
            };
            if before_ok && bytes[i..i + listagg_len].eq_ignore_ascii_case(listagg_kw) {
                let after = i + listagg_len;
                let after_ok = after >= len || {
                    let b = bytes[after];
                    !b.is_ascii_alphanumeric() && b != b'_'
                };
                if after_ok {
                    let (line, col) = line_col(source, i);
                    diags.push(Diagnostic {
                        rule: rule_name,
                        message: "LISTAGG() is Oracle/Snowflake-specific — use STRING_AGG(col, separator) for portable string aggregation".to_string(),
                        line,
                        col,
                    });
                    i += listagg_len;
                    continue;
                }
            }
        }

        i += 1;
    }

    diags
}
