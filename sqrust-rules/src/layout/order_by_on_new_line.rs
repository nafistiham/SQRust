use super::clause_after_on_same_line;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct OrderByOnNewLine;

impl Rule for OrderByOnNewLine {
    fn name(&self) -> &'static str {
        "Layout/OrderByOnNewLine"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        clause_after_on_same_line(ctx, &["ORDER", "BY"], &[&["WHERE"], &["GROUP", "BY"], &["HAVING"]])
            .map(|(line, col)| Diagnostic {
                rule: self.name(),
                message: "ORDER BY clause is on the same line as a preceding clause; prefer placing ORDER BY on a new line for readability".to_string(),
                line,
                col,
            })
            .collect()
    }
}
