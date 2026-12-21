use sqrust_core::{line_col, Diagnostic, FileContext, Rule, SkipMap};
use std::collections::HashSet;

pub struct ExecuteStatement;

impl Rule for ExecuteStatement {
    fn name(&self) -> &'static str {
        "Lint/ExecuteStatement"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let source = &ctx.source;
        let skip = ctx.skip_map();
        let mut diags = Vec::new();

        // Check for EXECUTE (longer keyword must be checked before EXEC to avoid double-matching)
        for (offset, line, col) in find_keyword_with_offset(source, "execute", skip) {
            // Ensure we don't also match this as EXEC (EXECUTE already caught it)
            let _ = offset; // offset used for dedup below
            diags.push(Diagnostic {
                rule: self.name(),
                message: "EXECUTE statement is dialect-specific (SQL Server/PostgreSQL); \
                          dynamic SQL execution should be avoided in portable queries"
                    .to_string(),
                line,
                col,
            });
        }

        // Collect EXECUTE offsets to avoid flagging EXEC at the same position
        let execute_offsets: HashSet<usize> = find_keyword_with_offset(source, "execute", skip)
            .into_iter()
            .map(|(off, _, _)| off)
            .collect();

        for (offset, line, col) in find_keyword_with_offset(source, "exec", skip) {
            // Skip if this position is covered by an EXECUTE match
            if execute_offsets.contains(&offset) {
                continue;
            }
            diags.push(Diagnostic {
                rule: self.name(),
                message: "EXEC is a SQL Server shorthand for EXECUTE; use standard SQL \
                          instead of dynamic execution"
                    .to_string(),
                line,
                col,
            });
        }

        diags.sort_by_key(|d| (d.line, d.col));
        diags
    }
}

fn find_keyword_with_offset(
    source: &str,
    keyword: &str,
    skip: &SkipMap,
) -> Vec<(usize, usize, usize)> {
    let lower = source.to_ascii_lowercase();
    let kw_len = keyword.len();
    let bytes = lower.as_bytes();
    let len = bytes.len();
    let mut results = Vec::new();
    let mut i = 0;
    while i + kw_len <= len {
        if !skip.is_skipped(i) && lower.as_bytes()[i..].starts_with(keyword.as_bytes()) {
            let before_ok = i == 0
                || {
                    let b = bytes[i - 1];
                    !b.is_ascii_alphanumeric() && b != b'_'
                };
            let after_pos = i + kw_len;
            let after_ok = after_pos >= len
                || {
                    let b = bytes[after_pos];
                    !b.is_ascii_alphanumeric() && b != b'_'
                };
            if before_ok && after_ok {
                let (line, col) = line_col(source, i);
                results.push((i, line, col));
            }
        }
        i += 1;
    }
    results
}
