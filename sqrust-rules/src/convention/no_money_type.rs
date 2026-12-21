use super::no_char_type::types;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct NoMoneyType;

impl Rule for NoMoneyType {
    fn name(&self) -> &'static str {
        "Convention/NoMoneyType"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        types(ctx, &["MONEY", "SMALLMONEY"])
            .into_iter()
            .map(|(name, i)| {
                let (line, col) = line_col(&ctx.source, ctx.tokens()[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: format!("Avoid {name} type — use DECIMAL or NUMERIC for portability"),
                    line,
                    col,
                }
            })
            .collect()
    }
}
