use super::blank_line_between_ctes::cte_lists;
use super::blank_line_between_statements::has_blank_line_before;
use super::spans_lines;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct BlankLineAfterCte;

impl Rule for BlankLineAfterCte {
    fn name(&self) -> &'static str {
        "Layout/BlankLineAfterCte"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        cte_lists(ctx)
            .filter_map(|list| main_query(ctx, list.end))
            .filter(|&query| spans_lines(ctx, query) && !has_blank_line_before(ctx, query))
            .map(|query| {
                let (line, col) = ctx.line_col(ctx.tokens()[query].start);
                Diagnostic {
                    rule: self.name(),
                    message: "Missing blank line between the last CTE and the main query"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// The first token of the query after a CTE list that ends before token `end`.
/// Some dialects allow a comma after the last CTE.
fn main_query(ctx: &FileContext, end: usize) -> Option<usize> {
    let tokens = ctx.tokens();
    let has_comma = tokens.get(end)?.is_symbol(&ctx.source, ',');
    let query = if has_comma { end + 1 } else { end };
    let ends_statement = [';', ')'].iter().any(|&symbol| {
        tokens
            .get(query)
            .is_some_and(|token| token.is_symbol(&ctx.source, symbol))
    });
    (query < tokens.len() && !ends_statement).then_some(query)
}
