use super::keyword_before;
use sqlparser::ast::{Spanned, Statement};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct DeleteWithoutWhere;

impl Rule for DeleteWithoutWhere {
    fn name(&self) -> &'static str {
        "Lint/DeleteWithoutWhere"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // Skip files that failed to parse — AST may be incomplete.
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            let Statement::Delete(delete) = stmt else {
                continue;
            };
            if delete.selection.is_none() {
                let (line, col) = keyword_before(ctx, "DELETE", delete.span().start);
                diags.push(Diagnostic {
                    rule: self.name(),
                    message: "DELETE without WHERE clause will delete all rows".to_string(),
                    line,
                    col,
                });
            }
        }
        diags
    }
}
