use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct NoNullDefault;

impl Rule for NoNullDefault {
    fn name(&self) -> &'static str {
        "Convention/NoNullDefault"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let clauses = super::clauses(ctx, &["TABLE", "DECLARE", "FUNCTION", "PROCEDURE"]);
        ctx.tokens()
            .windows(2)
            .enumerate()
            .filter(|(i, pair)| {
                pair[0].is_word(&ctx.source, "DEFAULT")
                    && pair[1].is_word(&ctx.source, "NULL")
                    && !is_needed(ctx, *i, clauses[*i])
            })
            .map(|(_, pair)| {
                let (line, col) = line_col(&ctx.source, pair[0].start);
                Diagnostic {
                    rule: self.name(),
                    message: "DEFAULT NULL is redundant; omit it to use the implicit default"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// `ALTER COLUMN a SET DEFAULT NULL` replaces an earlier default, and a
/// function's `a INT DEFAULT NULL` makes the parameter optional.
fn is_needed(ctx: &FileContext, default: usize, clause: Option<&str>) -> bool {
    let is_parameter = matches!(clause, Some("FUNCTION" | "PROCEDURE"));
    let is_change = default > 0 && ctx.tokens()[default - 1].is_word(&ctx.source, "SET");
    is_parameter || is_change
}
