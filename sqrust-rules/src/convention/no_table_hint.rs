use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct NoTableHint;

const HINTS: &[&str] = &[
    "NOLOCK", "READPAST", "UPDLOCK", "HOLDLOCK", "TABLOCK", "ROWLOCK", "PAGLOCK", "XLOCK",
    "NOEXPAND",
];

impl Rule for NoTableHint {
    fn name(&self) -> &'static str {
        "Convention/NoTableHint"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let source = &ctx.source;
        let skip = ctx.skip_map();
        let mut diags = Vec::new();

        for hint in HINTS {
            // Build the pattern: ( + hint + )
            let pattern = format!("({})", hint.to_ascii_lowercase());
            let lower = source.to_ascii_lowercase();
            let pat_len = pattern.len();
            let bytes = lower.as_bytes();
            let len = bytes.len();
            let mut i = 0;
            while i + pat_len <= len {
                if !skip.is_skipped(i) && lower.as_bytes()[i..].starts_with(pattern.as_bytes()) {
                    // Check all bytes in the match are not in the skip set
                    let all_code = (i..i + pat_len).all(|k| !skip.is_skipped(k));
                    if all_code {
                        // Check word boundary after closing paren (or at end)
                        let after = i + pat_len;
                        let after_ok = after >= len || {
                            let b = bytes[after];
                            !b.is_ascii_alphanumeric() && b != b'_'
                        };
                        if after_ok {
                            // Extract the actual-case hint from the original source
                            // hint portion starts at i+1, length = hint.len()
                            let hint_start = i + 1;
                            let hint_end = hint_start + hint.len();
                            let actual_hint = &source[hint_start..hint_end];
                            let (line, col) = line_col(source, i);
                            diags.push(Diagnostic {
                                rule: self.name(),
                                message: format!(
                                    "Table hint WITH ({actual_hint}) is SQL Server-specific; \
                                     use transaction isolation levels instead \
                                     (e.g. SET TRANSACTION ISOLATION LEVEL READ UNCOMMITTED)"
                                ),
                                line,
                                col,
                            });
                        }
                    }
                }
                i += 1;
            }
        }

        diags.sort_by_key(|d| (d.line, d.col));
        diags
    }
}
