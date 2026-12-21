use super::{display_name, name_position, repeated_names};
use sqlparser::ast::Statement;
use sqrust_core::{Diagnostic, FileContext, Rule};
use std::slice;

pub struct DuplicateColumnInCreate;

impl Rule for DuplicateColumnInCreate {
    fn name(&self) -> &'static str {
        "Lint/DuplicateColumnInCreate"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            if let Statement::CreateTable(create_table) = stmt {
                let columns = create_table
                    .columns
                    .iter()
                    .map(|c| slice::from_ref(&c.name));
                for column in repeated_names(columns, ctx.dialect.as_deref()) {
                    let (line, col) = name_position(ctx, column);
                    diags.push(Diagnostic {
                        rule: "Lint/DuplicateColumnInCreate",
                        message: format!(
                            "Column '{}' is defined more than once in CREATE TABLE",
                            display_name(column)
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
