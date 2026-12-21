use super::keyword_before;
use sqlparser::ast::{Spanned, Statement};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct MergeStatement;

impl Rule for MergeStatement {
    fn name(&self) -> &'static str {
        "Lint/MergeStatement"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let has_merge = matches!(
            ctx.dialect.as_deref(),
            Some("postgres" | "postgresql" | "bigquery" | "snowflake")
        );
        // Skip files that failed to parse — AST may be incomplete.
        if has_merge || !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            if let Statement::Merge { table, .. } = stmt {
                let (line, col) = keyword_before(ctx, "MERGE", table.span().start);
                diags.push(Diagnostic {
                    rule: self.name(),
                    message: "MERGE statement is not supported by all databases — verify that \
                              the target database has it"
                        .to_string(),
                    line,
                    col,
                });
            }
        }
        diags
    }
}
