use sqrust_core::{line_col, Diagnostic, FileContext, Rule, Token, TokenKind};

pub struct TopNWithoutOrder;

impl Rule for TopNWithoutOrder {
    fn name(&self) -> &'static str {
        "Convention/TopNWithoutOrder"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        (0..tokens.len())
            .filter_map(|select| {
                let top = top_of(&tokens[select..], &ctx.source)?;
                (!has_order_by(&tokens[select..], &ctx.source)).then_some(top)
            })
            .map(|top| {
                let (line, col) = line_col(&ctx.source, top.start);
                Diagnostic {
                    rule: self.name(),
                    message: "SELECT TOP without ORDER BY returns non-deterministic rows — add ORDER BY to get consistent results, and consider using LIMIT/FETCH FIRST for portable top-N queries".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// The `TOP` of a query that starts with `SELECT [DISTINCT | ALL] TOP n`. A
/// column named `top` has no number after it.
fn top_of<'a>(query: &'a [Token], source: &str) -> Option<&'a Token> {
    let (select, rest) = query.split_first()?;
    if !select.is_word(source, "SELECT") {
        return None;
    }
    let (top, count) = match rest {
        [all, top, count, ..] if all.is_word(source, "DISTINCT") || all.is_word(source, "ALL") => {
            (top, count)
        }
        [top, count, ..] => (top, count),
        _ => return None,
    };
    let is_count = count.kind == TokenKind::Jinja
        || count.is_symbol(source, '(')
        || count.text(source).starts_with(|c: char| c.is_ascii_digit());
    (top.is_word(source, "TOP") && is_count).then_some(top)
}

/// True if the query that starts at the first token has its own ORDER BY. One
/// in a subquery, a window or the other half of a UNION doesn't sort it.
fn has_order_by(query: &[Token], source: &str) -> bool {
    let depth = query[0].depth;
    let ends_query = |token: &&Token| {
        token.depth < depth
            || (token.depth == depth
                && (token.is_symbol(source, ';')
                    || ["UNION", "EXCEPT", "INTERSECT", "MINUS"]
                        .iter()
                        .any(|word| token.is_word(source, word))))
    };
    query
        .iter()
        .take_while(|token| !ends_query(token))
        .any(|token| token.depth == depth && token.is_word(source, "ORDER"))
}
