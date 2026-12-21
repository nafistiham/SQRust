use sqrust_core::{line_col, Diagnostic, FileContext, Rule, SkipMap};

pub struct OnConflictClause;

impl Rule for OnConflictClause {
    fn name(&self) -> &'static str {
        "Lint/OnConflictClause"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let has_on_conflict = matches!(
            ctx.dialect.as_deref(),
            Some("postgres" | "postgresql" | "duckdb")
        );
        if has_on_conflict {
            return Vec::new();
        }

        let source = &ctx.source;
        let skip = ctx.skip_map();
        let mut diags = Vec::new();

        for (line, col) in find_two_word_keyword(source, "on", "conflict", skip) {
            diags.push(Diagnostic {
                rule: self.name(),
                message: "ON CONFLICT is upsert syntax of PostgreSQL, SQLite and DuckDB — verify that the target database has it (MySQL uses INSERT ... ON DUPLICATE KEY UPDATE)"
                    .to_string(),
                line,
                col,
            });
        }

        diags.sort_by_key(|d| (d.line, d.col));
        diags
    }
}

/// Finds occurrences of `word1` followed by whitespace and `word2` (case-insensitive),
/// both at word boundaries, skipping positions in the skip set.
/// Returns 1-indexed (line, col) of `word1` for each match.
fn find_two_word_keyword(
    source: &str,
    word1: &str,
    word2: &str,
    skip: &SkipMap,
) -> Vec<(usize, usize)> {
    let lower = source.to_ascii_lowercase();
    let w1_len = word1.len();
    let w2_len = word2.len();
    let bytes = lower.as_bytes();
    let len = bytes.len();
    let mut results = Vec::new();
    let mut i = 0;

    while i + w1_len <= len {
        if skip.is_skipped(i) {
            i += 1;
            continue;
        }

        if !lower.as_bytes()[i..].starts_with(word1.as_bytes()) {
            i += 1;
            continue;
        }

        // Word boundary before word1
        let before_ok = i == 0
            || {
                let b = bytes[i - 1];
                !b.is_ascii_alphanumeric() && b != b'_'
            };

        // Word boundary after word1
        let after_w1 = i + w1_len;
        let after_w1_ok = after_w1 < len && {
            let b = bytes[after_w1];
            !b.is_ascii_alphanumeric() && b != b'_'
        };

        if before_ok && after_w1_ok {
            // Skip whitespace between word1 and word2
            let mut j = after_w1;
            while j < len
                && (bytes[j] == b' '
                    || bytes[j] == b'\t'
                    || bytes[j] == b'\n'
                    || bytes[j] == b'\r')
            {
                j += 1;
            }

            if j + w2_len <= len && !skip.is_skipped(j) && lower.as_bytes()[j..].starts_with(word2.as_bytes()) {
                // Word boundary after word2
                let after_w2 = j + w2_len;
                let after_w2_ok = after_w2 >= len
                    || {
                        let b = bytes[after_w2];
                        !b.is_ascii_alphanumeric() && b != b'_'
                    };

                if after_w2_ok {
                    let (line, col) = line_col(source, i);
                    results.push((line, col));
                }
            }
        }

        i += 1;
    }

    results
}
