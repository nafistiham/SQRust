use super::{display_name, join_constraint, name_position};
use sqlparser::ast::{
    Join, JoinConstraint, Query, Select, SetExpr, Statement, TableFactor, TableWithJoins, With,
};
use sqrust_core::scan::tokenize;
use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap, TokenKind};
use std::collections::HashSet;

pub struct DuplicateJoin;

impl Rule for DuplicateJoin {
    fn name(&self) -> &'static str {
        "Lint/DuplicateJoin"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }
        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            check_stmt(stmt, ctx, &mut diags);
        }
        diags
    }
}

fn check_stmt(stmt: &Statement, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if let Statement::Query(q) = stmt {
        check_query(q, ctx, diags);
    }
}

fn check_query(q: &Query, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if let Some(With { cte_tables, .. }) = &q.with {
        for cte in cte_tables {
            check_query(&cte.query, ctx, diags);
        }
    }
    check_set_expr(&q.body, ctx, diags);
}

fn check_set_expr(body: &SetExpr, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    match body {
        SetExpr::Select(s) => check_select(s, ctx, diags),
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, ctx, diags);
            check_set_expr(right, ctx, diags);
        }
        SetExpr::Query(q) => check_query(q, ctx, diags),
        _ => {}
    }
}

fn check_select(sel: &Select, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    for twj in &sel.from {
        check_table_with_joins(twj, ctx, diags);
    }
}

fn check_table_with_joins(twj: &TableWithJoins, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    check_factor_subqueries(&twj.relation, ctx, diags);

    let mut seen = HashSet::new();
    for join in &twj.joins {
        check_factor_subqueries(&join.relation, ctx, diags);
        let TableFactor::Table { name, .. } = &join.relation else {
            continue;
        };
        let Some(key) = join_key(join, ctx.dialect.as_deref()) else {
            continue;
        };
        if !seen.insert(key) {
            let (line, col) = name_position(ctx, &name.0);
            diags.push(Diagnostic {
                rule: "Lint/DuplicateJoin",
                message: format!(
                    "Table '{}' is joined more than once with the same condition",
                    display_name(&name.0)
                ),
                line,
                col,
            });
        }
    }
}

/// The joined table and its condition, in a form that two joins share if they
/// add the same rows. Their aliases differ, so those are left out: the key of
/// `JOIN t a ON a.id = x` is also that of `JOIN t b ON b.id = x`.
fn join_key(join: &Join, dialect: Option<&str>) -> Option<Vec<String>> {
    let condition = match join_constraint(&join.join_operator)? {
        JoinConstraint::On(condition) => condition.to_string(),
        JoinConstraint::Using(columns) => display_name(columns),
        // Cross joining a table with itself is a way to generate rows.
        JoinConstraint::Natural | JoinConstraint::None => return None,
    };
    let mut table = join.relation.clone();
    let TableFactor::Table { name, alias, .. } = &mut table else {
        return None;
    };
    let own_name = match alias.take() {
        Some(alias) => alias.name.value,
        None => name.0.last()?.value.clone(),
    };

    let text = format!("{table} ON {condition}");
    let tokens = tokenize(&text, &SkipMap::build(&text, dialect));
    let key = tokens.iter().enumerate().map(|(i, token)| {
        let word = token.text(&text);
        let is_qualifier = tokens
            .get(i + 1)
            .is_some_and(|next| next.is_symbol(&text, '.'));
        if is_qualifier
            && word
                .trim_matches(['"', '`'])
                .eq_ignore_ascii_case(&own_name)
        {
            return String::new();
        }
        match token.kind {
            TokenKind::Word => word.to_ascii_lowercase(),
            _ => word.to_string(),
        }
    });
    Some(key.collect())
}

fn check_factor_subqueries(tf: &TableFactor, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, ctx, diags);
    }
}
