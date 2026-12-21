use super::{display_name, name_position, repeated_names};
use sqlparser::ast::{AssignmentTarget, Statement};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct UpdateSetDuplicate;

impl Rule for UpdateSetDuplicate {
    fn name(&self) -> &'static str {
        "Lint/UpdateSetDuplicate"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // Skip files that failed to parse — AST may be incomplete.
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();

        for stmt in &ctx.statements {
            if let Statement::Update { assignments, .. } = stmt {
                let columns = assignments.iter().filter_map(|a| match &a.target {
                    AssignmentTarget::ColumnName(name) => Some(name.0.as_slice()),
                    AssignmentTarget::Tuple(_) => None,
                });
                for column in repeated_names(columns, ctx.dialect.as_deref()) {
                    let (line, col) = name_position(ctx, column);
                    diags.push(Diagnostic {
                        rule: self.name(),
                        message: format!(
                            "Column '{}' appears more than once in UPDATE SET clause",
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
