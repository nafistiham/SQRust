use super::report_nodes;
use crate::tree::Node;
use sqlparser::ast::{BinaryOperator, Expr, Value};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct DivisionByZero;

const MESSAGE: &str = "Division by zero literal; this will cause an error or return NULL";

impl Rule for DivisionByZero {
    fn name(&self) -> &'static str {
        "Ambiguous/DivisionByZero"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(
            ctx,
            self.name(),
            MESSAGE,
            |node| matches!(node, Node::Expr(expr) if divides_by_zero(expr)),
        )
    }
}

fn divides_by_zero(expr: &Expr) -> bool {
    let Expr::BinaryOp {
        op: BinaryOperator::Divide,
        right,
        ..
    } = expr
    else {
        return false;
    };
    matches!(right.as_ref(), Expr::Value(Value::Number(n, _)) if n.parse() == Ok(0.0))
}
