use super::{diagnostics, is_dialect};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct CastWithoutLength;

/// Each type, with the dialects where it has no limit unless one is given.
/// Elsewhere a missing length can mean 1, 30 or 255 characters, or an error.
const TYPES: &[(&str, &[&str])] = &[
    ("VARCHAR", &["duckdb", "postgres", "snowflake"]),
    ("NVARCHAR", &["duckdb", "postgres", "snowflake"]),
    ("CHAR", &["duckdb", "mysql"]),
    ("NCHAR", &["duckdb", "mysql"]),
];

impl Rule for CastWithoutLength {
    fn name(&self) -> &'static str {
        "Ambiguous/CastWithoutLength"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        let mut found = Vec::new();
        for (i, token) in tokens.iter().enumerate().skip(1) {
            let is_type = |(name, _): &&(&str, _)| token.is_word(&ctx.source, name);
            let Some((name, unlimited_in)) = TYPES.iter().find(is_type) else {
                continue;
            };
            let is_cast = tokens[i - 1].is_word(&ctx.source, "AS")
                && tokens
                    .get(i + 1)
                    .is_some_and(|next| next.is_symbol(&ctx.source, ')'));
            if is_cast && !is_dialect(ctx, unlimited_in) {
                let message = format!(
                    "CAST to {name} without length is implementation-defined; \
                     use {name}(N) with an explicit length"
                );
                found.push((tokens[i - 1].start, message));
            }
        }
        diagnostics(ctx, self.name(), found)
    }
}
