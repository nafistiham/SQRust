use super::{foreign_calls, ForeignFunction};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct ConvertFunction;

const FUNCTIONS: &[ForeignFunction] = &[
    ForeignFunction {
        name: "CONVERT",
        native_to: &["mysql"],
        message: "CONVERT() argument order varies by dialect (SQL Server: CONVERT(type, value), MySQL: CONVERT(value, type)); use CAST(value AS type) for standard SQL",
    },
];

impl Rule for ConvertFunction {
    fn name(&self) -> &'static str {
        "Ambiguous/ConvertFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        foreign_calls(ctx, self.name(), FUNCTIONS)
    }
}
