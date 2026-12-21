use super::{is_dialect, is_named, is_null, report_nodes};
use crate::tree::{arguments, Node};
use sqlparser::ast::Expr;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct ConcatFunctionNullArg;

const MESSAGE: &str =
    "CONCAT() with a NULL argument returns NULL in some databases and ignores it in others — use COALESCE to provide a fallback value";

impl Rule for ConcatFunctionNullArg {
    fn name(&self) -> &'static str {
        "Ambiguous/ConcatFunctionNullArg"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // They skip NULL arguments, so there the result is as expected.
        if is_dialect(ctx, &["postgres", "duckdb"]) {
            return Vec::new();
        }
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::Expr(Expr::Function(function)) => {
                is_named(function, "CONCAT") && arguments(function).any(is_null)
            }
            _ => false,
        })
    }
}
