use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct ExplicitJoinType;

/// Words before `JOIN` that say what kind of join it is.
const QUALIFIERS: &[&str] = &[
    "INNER",
    "LEFT",
    "RIGHT",
    "FULL",
    "OUTER",
    "CROSS",
    "NATURAL",
    "LATERAL",
    "SEMI",
    "ANTI",
    "ASOF",
    "POSITIONAL",
];

impl Rule for ExplicitJoinType {
    fn name(&self) -> &'static str {
        "Convention/ExplicitJoinType"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        let is_qualified = |join: usize| {
            join > 0
                && QUALIFIERS
                    .iter()
                    .any(|word| tokens[join - 1].is_word(&ctx.source, word))
        };
        tokens
            .iter()
            .enumerate()
            .filter(|(i, token)| token.is_word(&ctx.source, "JOIN") && !is_qualified(*i))
            .map(|(_, token)| {
                let (line, col) = line_col(&ctx.source, token.start);
                Diagnostic {
                    rule: self.name(),
                    message:
                        "Bare JOIN defaults to INNER JOIN — use INNER JOIN explicitly for clarity"
                            .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
