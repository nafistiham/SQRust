use super::{starts_line, starts_statement};
use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};

pub struct AliasOnNewLine;

impl Rule for AliasOnNewLine {
    fn name(&self) -> &'static str {
        "Layout/AliasOnNewLine"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        let is = |i: usize, words: &[&str]| {
            words
                .iter()
                .any(|word| tokens[i].is_word(&ctx.source, word))
        };
        let mut diags = Vec::new();
        // Between CREATE and its query, AS introduces the body.
        let mut is_before_body = false;

        for (i, token) in tokens.iter().enumerate() {
            if starts_statement(ctx, i) {
                is_before_body = is(i, &["CREATE", "ALTER"]);
            } else if is(i, &["SELECT"]) {
                is_before_body = false;
            }
            if is_before_body || !is(i, &["AS"]) || !starts_line(ctx, i) || !is_alias(ctx, i) {
                continue;
            }
            let (line, col) = ctx.line_col(token.start);
            diags.push(Diagnostic {
                rule: self.name(),
                message: "Table alias AS keyword is on a new line — place the alias on the same line as the table name".to_string(),
                line,
                col,
            });
        }

        diags
    }
}

/// True if the `AS` at token `i` gives a name to a table or an expression that
/// could have it on the same line. After the `)` of a subquery or a `{{ }}` tag,
/// a new line is fine. Before `(` or a query it introduces the body of a CTE or
/// a view, and in `CAST(a AS INT)` it introduces a type.
fn is_alias(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    let Some(before) = i.checked_sub(1) else {
        return false;
    };
    let is_body = tokens.get(i + 1).is_some_and(|next| {
        next.is_symbol(&ctx.source, '(')
            || next.is_word(&ctx.source, "SELECT")
            || next.is_word(&ctx.source, "WITH")
    });
    let is_after_block =
        tokens[before].is_symbol(&ctx.source, ')') || tokens[before].kind == TokenKind::Jinja;
    !is_after_block && !is_body && !is_in_cast(ctx, i)
}

fn is_in_cast(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    let parenthesis = (0..i).rev().find(|&j| tokens[j].depth < tokens[i].depth);
    parenthesis
        .and_then(|j| j.checked_sub(1))
        .is_some_and(|function| {
            let name = tokens[function].text(&ctx.source).to_ascii_uppercase();
            name.ends_with("CAST")
        })
}
