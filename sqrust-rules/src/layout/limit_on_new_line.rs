use super::clause_after_on_same_line;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct LimitOnNewLine;

impl Rule for LimitOnNewLine {
    fn name(&self) -> &'static str {
        "Layout/LimitOnNewLine"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        const CLAUSES: &[(&[&str], &str)] = &[
            (&["LIMIT"], "LIMIT clause is on the same line as ORDER BY; prefer placing LIMIT on a new line for readability"),
            (&["FETCH", "FIRST"], "FETCH FIRST/NEXT clause is on the same line as ORDER BY; prefer placing FETCH on a new line for readability"),
            (&["FETCH", "NEXT"], "FETCH FIRST/NEXT clause is on the same line as ORDER BY; prefer placing FETCH on a new line for readability"),
        ];
        CLAUSES
            .iter()
            .flat_map(|(clause, message)| {
                clause_after_on_same_line(ctx, clause, &[&["ORDER", "BY"]]).map(|(line, col)| {
                    Diagnostic {
                        rule: self.name(),
                        message: message.to_string(),
                        line,
                        col,
                    }
                })
            })
            .collect()
    }
}
