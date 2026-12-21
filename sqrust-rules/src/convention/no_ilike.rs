use sqrust_core::{is_word_byte, line_col, Diagnostic, FileContext, Rule, SkipMap};

pub struct NoIlike;

const MESSAGE: &str =
    "ILIKE is PostgreSQL-specific; use LOWER(col) LIKE LOWER(pattern) for portable case-insensitive matching";

impl Rule for NoIlike {
    fn name(&self) -> &'static str {
        "Convention/NoIlike"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if super::has_dialect(ctx, &["postgres", "snowflake", "duckdb"]) {
            return Vec::new();
        }
        find_violations(&ctx.source, ctx.skip_map(), self.name())
    }
}

fn find_violations(source: &str, skip: &SkipMap, rule_name: &'static str) -> Vec<Diagnostic> {
    if source.is_empty() {
        return Vec::new();
    }

    let lower = source.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let len = bytes.len();
    let keyword = b"ilike";
    let kw_len = keyword.len();
    let mut diags = Vec::new();
    let mut i = 0;

    while i + kw_len <= len {
        if skip.is_skipped(i) {
            i += 1;
            continue;
        }

        if &bytes[i..i + kw_len] != keyword {
            i += 1;
            continue;
        }

        // Word boundary before
        let before_ok = i == 0 || !is_word_byte(bytes[i - 1]);
        // Word boundary after
        let after_pos = i + kw_len;
        let after_ok = after_pos >= len || !is_word_byte(bytes[after_pos]);

        if before_ok && after_ok {
            let (line, col) = line_col(source, i);
            diags.push(Diagnostic {
                rule: rule_name,
                message: MESSAGE.to_string(),
                line,
                col,
            });
            i = after_pos;
        } else {
            i += 1;
        }
    }

    diags
}
