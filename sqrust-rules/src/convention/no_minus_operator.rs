use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct NoMinusOperator;

impl Rule for NoMinusOperator {
    fn name(&self) -> &'static str {
        "Convention/NoMinusOperator"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if ctx.is_dialect(&["snowflake"]) {
            return Vec::new();
        }
        // `SELECT a minus` names a column. The operator has a query after it.
        let starts_query = |i: usize| {
            ctx.tokens().get(i).is_some_and(|token| {
                token.is_symbol(&ctx.source, '(')
                    || ["SELECT", "WITH", "ALL", "DISTINCT"]
                        .iter()
                        .any(|word| token.is_word(&ctx.source, word))
            })
        };
        ctx.tokens()
            .iter()
            .enumerate()
            .filter(|(i, token)| token.is_word(&ctx.source, "MINUS") && starts_query(i + 1))
            .map(|(_, token)| {
                let (line, col) = ctx.line_col(token.start);
                Diagnostic {
                    rule: self.name(),
                    message: "MINUS is Oracle-specific; use EXCEPT for standard SQL set difference"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
