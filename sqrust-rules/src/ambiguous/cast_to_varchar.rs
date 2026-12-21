use super::report_nodes;
use crate::tree::Node;
use sqlparser::ast::{DataType, Expr};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct CastToVarchar;

const MESSAGE: &str = "CAST to VARCHAR without length — default length varies by dialect \
     (1, 255, or unlimited); specify explicit length e.g. VARCHAR(255)";

impl Rule for CastToVarchar {
    fn name(&self) -> &'static str {
        "Ambiguous/CastToVarchar"
    }

    // CastWithoutLength reports the same casts.
    fn enabled_by_default(&self) -> bool {
        false
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(
            ctx,
            self.name(),
            MESSAGE,
            |node| matches!(node, Node::Expr(Expr::Cast { data_type, .. }) if lacks_length(data_type)),
        )
    }
}

fn lacks_length(data_type: &DataType) -> bool {
    matches!(
        data_type,
        DataType::Varchar(None)
            | DataType::Nvarchar(None)
            | DataType::CharVarying(None)
            | DataType::Char(None)
    )
}
