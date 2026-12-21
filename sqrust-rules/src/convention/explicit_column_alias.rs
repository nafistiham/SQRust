use sqlparser::ast::{Ident, Query, Select, SelectItem, SetExpr, Statement, TableFactor};
use sqrust_core::{line_col, line_spans, Diagnostic, FileContext, Rule};

pub struct ExplicitColumnAlias;

impl Rule for ExplicitColumnAlias {
    fn name(&self) -> &'static str {
        "Convention/ExplicitColumnAlias"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut aliases = Vec::new();
        for stmt in &ctx.statements {
            if let Statement::Query(query) = stmt {
                collect_from_query(query, &mut aliases);
            }
        }

        let line_starts: Vec<usize> = line_spans(ctx.sql()).map(|line| line.start).collect();
        aliases
            .into_iter()
            .filter_map(|alias| {
                let offset = offset_of(ctx, &line_starts, alias)?;
                if follows_as(ctx, offset) {
                    return None;
                }
                let (line, col) = line_col(&ctx.source, offset);
                Some(Diagnostic {
                    rule: self.name(),
                    message: format!(
                        "Column alias '{}' omits the AS keyword — use 'expression AS alias' for clarity",
                        alias.value
                    ),
                    line,
                    col,
                })
            })
            .collect()
    }
}

/// The byte offset of a name from the syntax tree, which only knows its line
/// and column.
fn offset_of(ctx: &FileContext, line_starts: &[usize], name: &Ident) -> Option<usize> {
    let position = name.span.start;
    let line = (position.line as usize).checked_sub(1)?;
    let column = (position.column as usize).checked_sub(1)?;
    let start = *line_starts.get(line)?;
    let (offset, _) = ctx.sql()[start..].char_indices().nth(column)?;
    Some(start + offset)
}

fn follows_as(ctx: &FileContext, offset: usize) -> bool {
    let tokens = ctx.tokens();
    let index = tokens.partition_point(|token| token.start < offset);
    index > 0 && tokens[index - 1].is_word(&ctx.source, "AS")
}

fn collect_from_query<'a>(query: &'a Query, aliases: &mut Vec<&'a Ident>) {
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            collect_from_query(&cte.query, aliases);
        }
    }
    collect_from_set_expr(&query.body, aliases);
}

fn collect_from_set_expr<'a>(expr: &'a SetExpr, aliases: &mut Vec<&'a Ident>) {
    match expr {
        SetExpr::Select(select) => collect_from_select(select, aliases),
        SetExpr::Query(inner) => collect_from_query(inner, aliases),
        SetExpr::SetOperation { left, right, .. } => {
            collect_from_set_expr(left, aliases);
            collect_from_set_expr(right, aliases);
        }
        _ => {}
    }
}

fn collect_from_select<'a>(select: &'a Select, aliases: &mut Vec<&'a Ident>) {
    for item in &select.projection {
        if let SelectItem::ExprWithAlias { alias, .. } = item {
            aliases.push(alias);
        }
    }
    for twj in &select.from {
        collect_from_table(&twj.relation, aliases);
        for join in &twj.joins {
            collect_from_table(&join.relation, aliases);
        }
    }
}

fn collect_from_table<'a>(table: &'a TableFactor, aliases: &mut Vec<&'a Ident>) {
    if let TableFactor::Derived { subquery, .. } = table {
        collect_from_query(subquery, aliases);
    }
}
