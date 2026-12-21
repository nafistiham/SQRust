use super::{foreign_calls, ForeignFunction};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct SubstringFunction;

const FUNCTIONS: &[ForeignFunction] = &[
    ForeignFunction {
        name: "SUBSTR",
        native_to: &["bigquery", "duckdb", "mysql", "postgres", "snowflake"],
        message: "SUBSTR() is a non-standard alias — use SUBSTRING(str, start, length) for maximum portability",
    },
    ForeignFunction {
        name: "MID",
        native_to: &["mysql"],
        message: "MID() is MySQL-specific — use SUBSTRING(str, start, length) for portable substring extraction",
    },
];

impl Rule for SubstringFunction {
    fn name(&self) -> &'static str {
        "Ambiguous/SubstringFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        foreign_calls(ctx, self.name(), FUNCTIONS)
    }
}
