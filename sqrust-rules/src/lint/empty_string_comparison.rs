use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct EmptyStringComparison;

impl Rule for EmptyStringComparison {
    fn name(&self) -> &'static str {
        "Lint/EmptyStringComparison"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let source = &ctx.source;
        let bytes = source.as_bytes();
        let len = bytes.len();
        let skip = ctx.skip_map();

        let mut diags = Vec::new();
        let mut i = 0;

        while i < len {
            // Only examine bytes outside strings/comments.
            if skip[i] {
                i += 1;
                continue;
            }

            // Try to match one of: `!=`, `<>`, `=` (in that order so we
            // don't accidentally consume just the `!` or `<` alone).
            let (op_len, op_start) = if i + 1 < len
                && bytes[i] == b'!'
                && bytes[i + 1] == b'='
                && !skip[i + 1]
            {
                (2, i)
            } else if i + 1 < len
                && bytes[i] == b'<'
                && bytes[i + 1] == b'>'
                && !skip[i + 1]
            {
                (2, i)
            } else if bytes[i] == b'=' {
                (1, i)
            } else {
                i += 1;
                continue;
            };

            let after_op = op_start + op_len;

            // Skip whitespace after operator (outside skip regions).
            let mut j = after_op;
            while j < len && bytes[j].is_ascii_whitespace() && !skip[j] {
                j += 1;
            }

            // An empty string is a literal of just its two quotes. In `''''` they
            // only start a longer one, whose value is an apostrophe.
            if bytes[j..].starts_with(b"''") && skip.region_end(j) == j + 2 {
                let (line, col) = line_col(source, op_start);
                diags.push(Diagnostic {
                    rule: self.name(),
                    message: "Comparison with empty string; consider checking for NULL as well"
                        .to_string(),
                    line,
                    col,
                });

                // Advance past the operator and empty string so we don't
                // re-scan them.
                i = j + 2;
                continue;
            }

            i += op_len;
        }

        diags
    }
}
