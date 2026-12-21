use super::{diagnostics, is_dialect};
use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};

pub struct LikeEscapeChar;

impl Rule for LikeEscapeChar {
    fn name(&self) -> &'static str {
        "Ambiguous/LikeEscapeChar"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // A backslash escapes by default there.
        if is_dialect(ctx, &["bigquery", "mysql", "postgres"]) {
            return Vec::new();
        }
        // In Snowflake a backslash has to be escaped in the string itself.
        let is_doubled = is_dialect(ctx, &["snowflake"]);
        let escape = if is_doubled { r"'\\'" } else { r"'\'" };
        let message = format!(
            r"LIKE pattern uses backslash escape (\_ or \%) which requires an ESCAPE clause in standard SQL; add ESCAPE {escape} or use dialect-specific syntax"
        );
        let tokens = ctx.tokens();
        let mut found = Vec::new();
        for (i, token) in tokens.iter().enumerate().skip(1) {
            let is_like = |word| tokens[i - 1].is_word(&ctx.source, word);
            let is_pattern =
                token.kind == TokenKind::String && (is_like("LIKE") || is_like("ILIKE"));
            let has_escape = tokens
                .get(i + 1)
                .is_some_and(|next| next.is_word(&ctx.source, "ESCAPE"));
            let pattern = token.text(&ctx.source);
            let is_escaped = pattern.contains(r"\_") || pattern.contains(r"\%");
            if is_pattern && is_escaped && !has_escape {
                found.push((token.start, message.clone()));
            }
        }
        diagnostics(ctx, self.name(), found)
    }
}
