use sqlparser::ast::{JoinOperator, Query, Select, SetExpr, Statement, TableFactor};
use sqrust_core::{is_word_byte, line_col, Diagnostic, FileContext, Rule, SkipMap};

pub struct LeftJoin;

impl Rule for LeftJoin {
    fn name(&self) -> &'static str {
        "Convention/LeftJoin"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }
        let mut diags = Vec::new();
        let mut count = 0usize;
        for stmt in &ctx.statements {
            if let Statement::Query(q) = stmt {
                check_query(q, ctx.skip_map(), ctx.sql(), &mut count, &mut diags);
            }
        }
        diags
    }
}

fn check_query(
    q: &Query,
    skip: &SkipMap,
    src: &str,
    count: &mut usize,
    diags: &mut Vec<Diagnostic>,
) {
    if let Some(with) = &q.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, skip, src, count, diags);
        }
    }
    check_set_expr(&q.body, skip, src, count, diags);
}

fn check_set_expr(
    expr: &SetExpr,
    skip: &SkipMap,
    src: &str,
    count: &mut usize,
    diags: &mut Vec<Diagnostic>,
) {
    match expr {
        SetExpr::Select(sel) => check_select(sel, skip, src, count, diags),
        SetExpr::Query(q) => check_query(q, skip, src, count, diags),
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, skip, src, count, diags);
            check_set_expr(right, skip, src, count, diags);
        }
        _ => {}
    }
}

fn check_select(
    sel: &Select,
    skip: &SkipMap,
    src: &str,
    count: &mut usize,
    diags: &mut Vec<Diagnostic>,
) {
    for twj in &sel.from {
        recurse_factor(&twj.relation, skip, src, count, diags);
        for join in &twj.joins {
            recurse_factor(&join.relation, skip, src, count, diags);
            if is_right_join(&join.join_operator) {
                let occ = *count;
                *count += 1;
                if let Some(offset) = find_nth_keyword(src, skip, b"RIGHT", occ) {
                    let (line, col) = line_col(src, offset);
                    diags.push(Diagnostic {
                        rule: "Convention/LeftJoin",
                        message: "Prefer LEFT JOIN over RIGHT JOIN; rewrite from the other table's perspective".to_string(),
                        line,
                        col,
                    });
                }
            }
        }
    }
}

fn recurse_factor(
    tf: &TableFactor,
    skip: &SkipMap,
    src: &str,
    count: &mut usize,
    diags: &mut Vec<Diagnostic>,
) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, skip, src, count, diags);
    }
}

fn is_right_join(op: &JoinOperator) -> bool {
    matches!(
        op,
        JoinOperator::RightOuter(_) | JoinOperator::RightSemi(_) | JoinOperator::RightAnti(_)
    )
}

fn find_nth_keyword(source: &str, skip: &SkipMap, keyword: &[u8], nth: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let kw_len = keyword.len();
    let len = bytes.len();
    let mut count = 0;
    let mut i = 0;
    while i + kw_len <= len {
        if !skip.is_code(i) {
            i += 1;
            continue;
        }
        let before_ok = i == 0 || !is_word_byte(bytes[i - 1]);
        if !before_ok {
            i += 1;
            continue;
        }
        let matches = bytes[i..i + kw_len]
            .iter()
            .zip(keyword.iter())
            .all(|(&a, &b)| a.eq_ignore_ascii_case(&b));
        if matches {
            let end = i + kw_len;
            let after_ok = end >= len || !is_word_byte(bytes[end]);
            let all_code = (i..end).all(|k| skip.is_code(k));
            if after_ok && all_code {
                if count == nth {
                    return Some(i);
                }
                count += 1;
                i += kw_len;
                continue;
            }
        }
        i += 1;
    }
    None
}
