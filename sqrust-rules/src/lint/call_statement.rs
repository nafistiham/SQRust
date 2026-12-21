use sqrust_core::{line_col, Diagnostic, FileContext, Rule, SkipMap};

pub struct CallStatement;

impl Rule for CallStatement {
    fn name(&self) -> &'static str {
        "Lint/CallStatement"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let source = &ctx.source;
        let skip = ctx.skip_map();
        let mut diags = Vec::new();

        for (_offset, line, col) in find_keyword_with_offset(source, "call", skip) {
            diags.push(Diagnostic {
                rule: self.name(),
                message: "CALL statement invokes a stored procedure; consider using a SELECT or \
                          DML statement for portable SQL"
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
