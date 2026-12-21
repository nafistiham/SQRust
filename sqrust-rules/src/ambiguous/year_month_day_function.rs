use super::{foreign_calls, ForeignFunction};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct YearMonthDayFunction;

const FUNCTIONS: &[ForeignFunction] = &[
    ForeignFunction {
        name: "YEAR",
        native_to: &["duckdb", "mysql", "snowflake"],
        message: "YEAR() is not ANSI SQL; use EXTRACT(YEAR FROM col) for standard SQL",
    },
    ForeignFunction {
        name: "MONTH",
        native_to: &["duckdb", "mysql", "snowflake"],
        message: "MONTH() is not ANSI SQL; use EXTRACT(MONTH FROM col) for standard SQL",
    },
    ForeignFunction {
        name: "DAY",
        native_to: &["duckdb", "mysql", "snowflake"],
        message: "DAY() is not ANSI SQL; use EXTRACT(DAY FROM col) for standard SQL",
    },
    ForeignFunction {
        name: "HOUR",
        native_to: &["duckdb", "mysql", "snowflake"],
        message: "HOUR() is not ANSI SQL; use EXTRACT(HOUR FROM col) for standard SQL",
    },
    ForeignFunction {
        name: "MINUTE",
        native_to: &["duckdb", "mysql", "snowflake"],
        message: "MINUTE() is not ANSI SQL; use EXTRACT(MINUTE FROM col) for standard SQL",
    },
    ForeignFunction {
        name: "SECOND",
        native_to: &["duckdb", "mysql", "snowflake"],
        message: "SECOND() is not ANSI SQL; use EXTRACT(SECOND FROM col) for standard SQL",
    },
];

impl Rule for YearMonthDayFunction {
    fn name(&self) -> &'static str {
        "Ambiguous/YearMonthDayFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        foreign_calls(ctx, self.name(), FUNCTIONS)
    }
}
