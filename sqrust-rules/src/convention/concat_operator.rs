use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct ConcatOperator;

/// Scans `source` for `||` operators outside strings/comments.
/// Returns the byte offset of the first `|` for each occurrence.
fn find_concat_offsets(source: &str, skip: &[bool]) -> Vec<usize> {
    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut results = Vec::new();
    let mut i = 0;

    while i + 1 < len {
        if skip[i] {
            i += 1;
            continue;
        }

        if bytes[i] == b'|' && bytes[i + 1] == b'|' && !skip[i + 1] {
            results.push(i);
            // Skip both bytes to avoid re-matching the second `|`
            i += 2;
            continue;
        }

        i += 1;
    }

    results
}

impl Rule for ConcatOperator {
    fn name(&self) -> &'static str {
        "Convention/ConcatOperator"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // Everywhere else `||` is the standard way to concatenate.
        if ctx.dialect.as_deref() != Some("mysql") || !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let source = &ctx.source;
        let skip = ctx.skip_map();
        let offsets = find_concat_offsets(source, skip);

        offsets
            .into_iter()
            .map(|offset| {
                let (line, col) = line_col(source, offset);
                Diagnostic {
                    rule: self.name(),
                    message: "|| means OR in MySQL; use CONCAT() to join strings, or write OR"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
