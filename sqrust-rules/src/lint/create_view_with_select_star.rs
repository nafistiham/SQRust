use super::find_create;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct CreateViewWithSelectStar;

impl Rule for CreateViewWithSelectStar {
    fn name(&self) -> &'static str {
        "Lint/CreateViewWithSelectStar"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_create(ctx, "VIEW")
            .into_iter()
            .filter(|&(_, view)| exposes_star(ctx, view))
            .map(|(create, _)| {
                let (line, col) = line_col(&ctx.source, ctx.tokens()[create].start);
                Diagnostic {
                    rule: self.name(),
                    message: "CREATE VIEW with SELECT * is fragile; new columns added to \
                              underlying tables will not appear in the view"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// True if the view's own columns include a `*`. One in a CTE or a subquery,
/// such as `EXISTS (SELECT * ...)`, sits in deeper parentheses. It doesn't
/// decide which columns the view has.
fn exposes_star(ctx: &FileContext, view: usize) -> bool {
    let source = &ctx.source;
    let rest = &ctx.tokens()[view..];
    let end = rest.iter().position(|t| t.is_symbol(source, ';'));
    let statement = &rest[..end.unwrap_or(rest.len())];
    let view_depth = statement[0].depth;
    let Some(start) = statement
        .iter()
        .position(|t| t.depth == view_depth && t.is_word(source, "AS"))
    else {
        return false;
    };
    let query = &statement[start + 1..];
    // `AS (SELECT ...)` puts the whole query in parentheses.
    let parentheses = query
        .iter()
        .take_while(|t| t.is_symbol(source, '('))
        .count();
    let depth = view_depth + parentheses;

    query.windows(2).any(|pair| {
        let starts_column = ["SELECT", "DISTINCT", "ALL"]
            .iter()
            .any(|word| pair[0].is_word(source, word))
            || pair[0].is_symbol(source, ',')
            || pair[0].is_symbol(source, '.');
        pair[1].depth == depth && pair[1].is_symbol(source, '*') && starts_column
    })
}
