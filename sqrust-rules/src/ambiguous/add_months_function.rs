use super::{foreign_calls, ForeignFunction};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct AddMonthsFunction;

const FUNCTIONS: &[ForeignFunction] = &[
    ForeignFunction {
        name: "ADD_MONTHS",
        native_to: &["snowflake"],
        message: "ADD_MONTHS() is Oracle-specific; use standard interval arithmetic (date + INTERVAL n MONTH) for portable SQL",
    },
    ForeignFunction {
        name: "MONTHS_BETWEEN",
        native_to: &["snowflake"],
        message: "MONTHS_BETWEEN() is Oracle-specific; use DATEDIFF or interval subtraction depending on your dialect",
    },
];

impl Rule for AddMonthsFunction {
    fn name(&self) -> &'static str {
        "Ambiguous/AddMonthsFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        foreign_calls(ctx, self.name(), FUNCTIONS)
    }
}
