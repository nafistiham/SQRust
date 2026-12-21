use sqlparser::ast::{
    BinaryOperator, Expr, JoinOperator, Query, Select, SetExpr, Statement, TableFactor,
};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct JoinConditionStyle;

impl Rule for JoinConditionStyle {
    fn name(&self) -> &'static str {
        "Convention/JoinConditionStyle"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }
        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            if let Statement::Query(q) = stmt {
                check_query(q, &mut diags);
            }
        }
        diags
    }
}

fn check_query(q: &Query, diags: &mut Vec<Diagnostic>) {
    if let Some(with) = &q.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, diags);
        }
    }
    check_set_expr(&q.body, diags);
}

fn check_set_expr(expr: &SetExpr, diags: &mut Vec<Diagnostic>) {
    match expr {
        SetExpr::Select(sel) => check_select(sel, diags),
        SetExpr::Query(q) => check_query(q, diags),
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, diags);
            check_set_expr(right, diags);
        }
        _ => {}
    }
}

fn check_select(sel: &Select, diags: &mut Vec<Diagnostic>) {
    for twj in &sel.from {
        recurse_factor(&twj.relation, diags);
        for join in &twj.joins {
            recurse_factor(&join.relation, diags);
        }
    }
    // WHERE drops the unmatched rows of an outer join, and ON keeps them, so
    // there the condition can't move.
    let has_outer_join = sel
        .from
        .iter()
        .flat_map(|twj| &twj.joins)
        .any(|join| is_outer(&join.join_operator));
    if has_outer_join {
        return;
    }
    if let Some(where_expr) = &sel.selection {
        collect_cross_table_eq(where_expr, diags);
    }
}

fn is_outer(join: &JoinOperator) -> bool {
    matches!(
        join,
        JoinOperator::LeftOuter(_)
            | JoinOperator::RightOuter(_)
            | JoinOperator::FullOuter(_)
            | JoinOperator::OuterApply
    )
}

fn recurse_factor(tf: &TableFactor, diags: &mut Vec<Diagnostic>) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, diags);
    }
}

fn collect_cross_table_eq(expr: &Expr, diags: &mut Vec<Diagnostic>) {
    match expr {
        Expr::BinaryOp { left, op, right } => {
            if matches!(op, BinaryOperator::Eq) {
                if let (Expr::CompoundIdentifier(l_parts), Expr::CompoundIdentifier(r_parts)) =
                    (left.as_ref(), right.as_ref())
                {
                    if l_parts.len() >= 2 && r_parts.len() >= 2 {
                        let l_table = l_parts[0].value.to_ascii_lowercase();
                        let r_table = r_parts[0].value.to_ascii_lowercase();
                        if l_table != r_table {
                            let start = l_parts[0].span.start;
                            diags.push(Diagnostic {
                                rule: "Convention/JoinConditionStyle",
                                message:
                                    "Join condition found in WHERE clause; move it to the ON clause"
                                        .to_string(),
                                line: start.line as usize,
                                col: start.column as usize,
                            });
                            return;
                        }
                    }
                }
            }
            collect_cross_table_eq(left, diags);
            collect_cross_table_eq(right, diags);
        }
        Expr::Nested(inner) => collect_cross_table_eq(inner, diags),
        _ => {}
    }
}
