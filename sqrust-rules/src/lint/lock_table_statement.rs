use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct LockTableStatement;

impl Rule for LockTableStatement {
    fn name(&self) -> &'static str {
        "Lint/LockTableStatement"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let source = &ctx.source;
        let skip = ctx.skip_map();
        let mut diags = Vec::new();

        let lower = source.to_lowercase();

        for (offset, line, col) in find_keyword_with_offset(source, "lock", skip) {
            // Find the next non-whitespace token after LOCK
            let after_lock = offset + "lock".len();
            let rest = &lower[after_lock..];
            let trimmed = rest.trim_start();
            if trimmed.starts_with("tables") || trimmed.starts_with("table") {
                // Make sure "table" or "tables" is followed by a word boundary
                let token = if trimmed.starts_with("tables") {
                    "tables"
                } else {
                    "table"
                };
                let after_token = token.len();
                let after_ok = after_token >= trimmed.len()
                    || {
                        let b = trimmed.as_bytes()[after_token];
                        !b.is_ascii_alphanumeric() && b != b'_'
                    };
                if after_ok {
                    diags.push(Diagnostic {
                        rule: self.name(),
                        message: "LOCK TABLE acquires an exclusive lock and blocks concurrent \
                                  sessions; use transactions or application-level locking instead"
                            .to_string(),
                        line,
                        col,
                    });
                }
            }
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
                results.push((i, line, col));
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
