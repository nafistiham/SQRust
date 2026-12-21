use super::like_percent_only::likes;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct LikeWithoutWildcard;

impl Rule for LikeWithoutWildcard {
    fn name(&self) -> &'static str {
        "Convention/LikeWithoutWildcard"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        // ILIKE 'alice' also matches 'ALICE', which `=` doesn't.
        likes(ctx)
            .filter(|like| !like.ignores_case && !like.pattern.contains(['%', '_']))
            .map(|like| {
                let (line, col) = line_col(&ctx.source, like.keyword.start);
                let (found, operator) = if like.is_negated {
                    ("NOT LIKE", "<>")
                } else {
                    ("LIKE", "=")
                };
                Diagnostic {
                    rule: self.name(),
                    message: format!("{found} with no wildcard characters; use {operator} instead"),
                    line,
                    col,
                }
            })
            .collect()
    }
}
