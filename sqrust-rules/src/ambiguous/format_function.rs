use super::{foreign_calls, ForeignFunction};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct FormatFunction;

const FUNCTIONS: &[ForeignFunction] = &[
    ForeignFunction {
        name: "FORMAT",
        native_to: &["bigquery", "duckdb", "mysql", "postgres"],
        message: "FORMAT() behavior differs between SQL Server and MySQL — use explicit CAST and string concatenation for portable number formatting",
    },
    ForeignFunction {
        name: "TO_CHAR",
        native_to: &["postgres", "snowflake"],
        message: "TO_CHAR() is Oracle/PostgreSQL-specific — use CAST or FORMAT functions specific to your target dialect",
    },
    ForeignFunction {
        name: "TO_VARCHAR",
        native_to: &["snowflake"],
        message: "TO_VARCHAR() is Snowflake-specific — use CAST(value AS VARCHAR) for portable type conversion",
    },
];

impl Rule for FormatFunction {
    fn name(&self) -> &'static str {
        "Ambiguous/FormatFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        foreign_calls(ctx, self.name(), FUNCTIONS)
    }
}
