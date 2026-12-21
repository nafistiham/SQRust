use super::alter_table_add_not_null_without_default::find_unfilled_columns;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct AddColumnWithoutDefault;

impl Rule for AddColumnWithoutDefault {
    fn name(&self) -> &'static str {
        "Lint/AddColumnWithoutDefault"
    }

    /// `AlterTableAddNotNullWithoutDefault` reports the same columns, and says
    /// what goes wrong.
    fn enabled_by_default(&self) -> bool {
        false
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_unfilled_columns(ctx)
            .into_iter()
            .map(|column| {
                let (line, col) = line_col(&ctx.source, column.start);
                Diagnostic {
                    rule: self.name(),
                    message:
                        "ADD COLUMN with NOT NULL but no DEFAULT fails if the table has rows; \
                              consider adding a DEFAULT value"
                            .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
