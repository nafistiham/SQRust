use super::like_percent_only::{likes, Like};
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct LikeTautology;

impl Rule for LikeTautology {
    fn name(&self) -> &'static str {
        "Convention/LikeTautology"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        likes(ctx)
            .filter(is_tautology)
            .map(|like| {
                let (line, col) = line_col(&ctx.source, like.keyword.start);
                Diagnostic {
                    rule: self.name(),
                    message:
                        "LIKE '%' is true for every value except NULL; use IS NOT NULL instead"
                            .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// `NOT LIKE '%'` is the opposite, and `LikePercentOnly` reports it.
fn is_tautology(like: &Like) -> bool {
    !like.is_negated && !like.pattern.is_empty() && like.pattern.chars().all(|c| c == '%')
}
