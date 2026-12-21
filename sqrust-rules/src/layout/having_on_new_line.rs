use super::clause_after_on_same_line;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct HavingOnNewLine;

impl Rule for HavingOnNewLine {
    fn name(&self) -> &'static str {
        "Layout/HavingOnNewLine"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        clause_after_on_same_line(ctx, &["HAVING"], &[&["GROUP", "BY"]])
            .map(|(line, col)| Diagnostic {
                rule: self.name(),
                message: "HAVING clause is on the same line as GROUP BY; prefer placing HAVING on a new line for readability".to_string(),
                line,
                col,
            })
            .collect()
    }
}
