use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct Coalesce;

/// Functions that COALESCE replaces. NVL2 isn't one: `NoNvl2` covers it.
const FUNCTIONS: &[&str] = &["ISNULL", "IFNULL", "NVL"];

impl Rule for Coalesce {
    fn name(&self) -> &'static str {
        "Convention/Coalesce"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        super::foreign_calls(ctx, FUNCTIONS)
            .filter(|&(_, i)| tokens[i].end == tokens[i + 1].start)
            .map(|(name, i)| {
                let (line, col) = ctx.line_col(tokens[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: format!("Use COALESCE instead of {name}()"),
                    line,
                    col,
                }
            })
            .collect()
    }
}
