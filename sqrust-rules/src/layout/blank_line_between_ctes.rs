use super::blank_line_between_statements::has_blank_line_before;
use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};

pub struct BlankLineBetweenCTEs;

impl Rule for BlankLineBetweenCTEs {
    fn name(&self) -> &'static str {
        "Layout/BlankLineBetweenCTEs"
    }

    /// The blank line may be on either side of the comma.
    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        cte_lists(ctx)
            .flat_map(|list| list.commas)
            .filter(|&comma| {
                !has_blank_line_before(ctx, comma) && !has_blank_line_before(ctx, comma + 1)
            })
            .map(|comma| {
                let (line, col) = ctx.line_col(tokens[comma].start);
                Diagnostic {
                    rule: self.name(),
                    message: "Missing blank line between CTE definitions — add a blank line after the ',' to improve readability".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// The CTEs of one `WITH`, as token indexes.
pub(super) struct CteList {
    /// The commas between two CTEs.
    pub commas: Vec<usize>,
    /// The token after the last CTE. It can be past the end.
    pub end: usize,
}

/// The CTE list of every `WITH` that has one. `WITH TIME ZONE` hasn't.
pub(super) fn cte_lists(ctx: &FileContext) -> impl Iterator<Item = CteList> + '_ {
    let tokens = ctx.tokens();
    (0..tokens.len())
        .filter(|&i| tokens[i].is_word(&ctx.source, "WITH"))
        .filter_map(|with| cte_list_after(ctx, with))
}

fn cte_list_after(ctx: &FileContext, with: usize) -> Option<CteList> {
    let tokens = ctx.tokens();
    let is_recursive = tokens.get(with + 1)?.is_word(&ctx.source, "RECURSIVE");
    let first = with + if is_recursive { 2 } else { 1 };

    let mut end = cte_end(ctx, first)?;
    let mut commas = Vec::new();
    while tokens
        .get(end)
        .is_some_and(|token| token.is_symbol(&ctx.source, ','))
    {
        let Some(next_end) = cte_end(ctx, end + 1) else {
            break;
        };
        commas.push(end);
        end = next_end;
    }
    Some(CteList { commas, end })
}

/// The token after the CTE that starts at `i`, or `None` if none does.
fn cte_end(ctx: &FileContext, i: usize) -> Option<usize> {
    named_cte_end(ctx, i).or_else(|| {
        let tokens = ctx.tokens();
        let is_comma = |i: usize| {
            tokens
                .get(i)
                .is_some_and(|token| token.is_symbol(&ctx.source, ','))
        };
        // A dbt macro can write a whole CTE: `WITH a AS (...), {{ b() }}`.
        let is_macro = tokens.get(i)?.kind == TokenKind::Jinja;
        (is_macro && (is_comma(i - 1) || is_comma(i + 1))).then_some(i + 1)
    })
}

/// The token after a CTE of the form
/// `name [(columns)] AS [[NOT] MATERIALIZED] (query)`.
fn named_cte_end(ctx: &FileContext, i: usize) -> Option<usize> {
    let tokens = ctx.tokens();
    let mut next = name_end(ctx, i)?;
    if tokens.get(next)?.is_symbol(&ctx.source, '(') {
        next = after_parentheses(ctx, next);
    }
    if !tokens.get(next)?.is_word(&ctx.source, "AS") {
        return None;
    }
    next += 1;
    for word in ["NOT", "MATERIALIZED"] {
        if tokens.get(next)?.is_word(&ctx.source, word) {
            next += 1;
        }
    }
    let is_query = tokens.get(next)?.is_symbol(&ctx.source, '(');
    is_query.then(|| after_parentheses(ctx, next))
}

/// The token after the name that starts at `i`. In a template a name can have
/// several parts, as in `orders_{{ year }}`.
fn name_end(ctx: &FileContext, i: usize) -> Option<usize> {
    let tokens = ctx.tokens();
    let is_name = |i: usize| {
        tokens.get(i).is_some_and(|token| {
            matches!(
                token.kind,
                TokenKind::Word | TokenKind::QuotedIdentifier | TokenKind::Jinja
            )
        })
    };
    let mut end = i;
    while is_name(end) && (end == i || tokens[end - 1].end == tokens[end].start) {
        end += 1;
    }
    (end > i).then_some(end)
}

/// The token after the parenthesis that closes the one at `open`.
fn after_parentheses(ctx: &FileContext, open: usize) -> usize {
    let tokens = ctx.tokens();
    (open + 1..tokens.len())
        .find(|&i| tokens[i].depth <= tokens[open].depth)
        .map_or(tokens.len(), |close| close + 1)
}
