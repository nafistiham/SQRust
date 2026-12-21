use super::keyword_before;
use sqlparser::ast::{Spanned, Statement};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct CreateIndexIfNotExists;

impl Rule for CreateIndexIfNotExists {
    fn name(&self) -> &'static str {
        "Lint/CreateIndexIfNotExists"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // MySQL has no IF NOT EXISTS here.
        let is_mysql = ctx.dialect.as_deref() == Some("mysql");
        // Skip files that failed to parse — AST may be incomplete.
        if is_mysql || !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();

        for stmt in &ctx.statements {
            if let Statement::CreateIndex(index) = stmt {
                if !index.if_not_exists {
                    let (line, col) = keyword_before(ctx, "CREATE", index.span().start);
                    let index_name = index
                        .name
                        .as_ref()
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "unnamed".to_string());

                    diags.push(Diagnostic {
                        rule: self.name(),
                        message: format!(
                            "CREATE INDEX '{}' is missing IF NOT EXISTS — use 'CREATE INDEX IF NOT EXISTS ...' for idempotent index creation",
                            index_name
                        ),
                        line,
                        col,
                    });
                }
            }
        }

        diags
    }
}
