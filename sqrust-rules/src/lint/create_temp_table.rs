use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct CreateTempTable;

impl Rule for CreateTempTable {
    fn name(&self) -> &'static str {
        "Lint/CreateTempTable"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let source = &ctx.source;
        let skip = ctx.skip_map();
        let mut diags = Vec::new();

        // Check CREATE TEMPORARY TABLE (longer pattern first to avoid double-matching)
        for (line, col) in find_keyword(source, "create temporary table", skip) {
            diags.push(Diagnostic {
                rule: self.name(),
                message: "CREATE TEMPORARY TABLE is dialect-specific and bypasses dbt model \
                          management — use a CTE or a dbt ephemeral model instead"
                    .to_string(),
                line,
                col,
            });
        }

        // Check CREATE TEMP TABLE
        for (line, col) in find_keyword(source, "create temp table", skip) {
            diags.push(Diagnostic {
                rule: self.name(),
                message: "CREATE TEMPORARY TABLE is dialect-specific and bypasses dbt model \
                          management — use a CTE or a dbt ephemeral model instead"
                    .to_string(),
                line,
                col,
            });
        }

        diags.sort_by_key(|d| (d.line, d.col));
        diags
    }
}

fn find_keyword(source: &str, keyword: &str, skip: &SkipMap) -> Vec<(usize, usize)> {
    let lower = source.to_lowercase();
    let kw_len = keyword.len();
    let bytes = lower.as_bytes();
    let len = bytes.len();
    let mut results = Vec::new();
    let mut i = 0;
    while i + kw_len <= len {
        if !skip.is_skipped(i) && lower[i..].starts_with(keyword) {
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
                let (line, col) = offset_to_line_col(source, i);
                results.push((line, col));
            }
        }
        i += 1;
    }
    results
}

fn offset_to_line_col(source: &str, offset: usize) -> (usize, usize) {
    let before = &source[..offset];
    let line = before.chars().filter(|&c| c == '\n').count() + 1;
    let col = before.rfind('\n').map(|p| offset - p - 1).unwrap_or(offset) + 1;
    (line, col)
}
