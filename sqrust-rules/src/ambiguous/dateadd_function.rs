use super::{foreign_calls, ForeignFunction};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct DateaddFunction;

const FUNCTIONS: &[ForeignFunction] = &[
    ForeignFunction {
        name: "DATEADD",
        native_to: &["snowflake"],
        message: "DATEADD() is SQL Server/Sybase-specific; use standard interval arithmetic (date + INTERVAL n unit) for portable SQL",
    },
    ForeignFunction {
        name: "DATE_ADD",
        native_to: &["bigquery", "duckdb", "mysql"],
        message: "DATE_ADD() is MySQL-specific; use standard interval arithmetic (date + INTERVAL n unit) for portable SQL",
    },
];

impl Rule for DateaddFunction {
    fn name(&self) -> &'static str {
        "Ambiguous/DateaddFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        foreign_calls(ctx, self.name(), FUNCTIONS)
    }
}
