use sqlparser::ast::Statement;
use sqrust_core::{is_word_byte, line_col, Diagnostic, FileContext, Rule, Token, TokenKind};

pub struct UnusedCte;

impl Rule for UnusedCte {
    fn name(&self) -> &'static str {
        "Lint/UnusedCte"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // Skip files that failed to parse — AST may be incomplete.
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            let Statement::Query(query) = stmt else {
                continue;
            };
            for cte in query.with.iter().flat_map(|with| &with.cte_tables) {
                let name = &cte.alias.name.value;
                let Some(definition) = find_definition(ctx, name) else {
                    continue;
                };
                if !is_used(ctx, name, definition) {
                    let (line, col) = line_col(&ctx.source, name_start(&definition));
                    diags.push(Diagnostic {
                        rule: self.name(),
                        message: format!("CTE '{}' is defined but never used", name),
                        line,
                        col,
                    });
                }
            }
        }
        diags
    }
}

/// The token that names the CTE: the first one followed by `AS` or a column
/// list.
fn find_definition(ctx: &FileContext, name: &str) -> Option<Token> {
    ctx.tokens()
        .windows(2)
        .find(|pair| {
            is_name(ctx, &pair[0], name)
                && (pair[1].is_word(&ctx.source, "AS") || pair[1].is_symbol(&ctx.source, '('))
        })
        .map(|pair| pair[0])
}

/// True if anything but the definition mentions the CTE. A macro may read it by
/// name, as in `{{ dbt_audit(cte_ref="final") }}`, so tags count too.
fn is_used(ctx: &FileContext, name: &str, definition: Token) -> bool {
    ctx.tokens()
        .iter()
        .filter(|token| token.start != definition.start)
        .any(|token| match token.kind {
            TokenKind::Jinja => contains_word(token.text(&ctx.source), name),
            _ => is_name(ctx, token, name),
        })
}

pub(super) fn is_name(ctx: &FileContext, token: &Token, name: &str) -> bool {
    match token.kind {
        TokenKind::Word => token.is_word(&ctx.source, name),
        TokenKind::QuotedIdentifier => {
            let quoted = token.text(&ctx.source);
            quoted[1..quoted.len() - 1].eq_ignore_ascii_case(name)
        }
        _ => false,
    }
}

/// Where the name itself starts, inside any quotes.
fn name_start(token: &Token) -> usize {
    token.start + usize::from(token.kind == TokenKind::QuotedIdentifier)
}

pub(super) fn contains_word(text: &str, word: &str) -> bool {
    let is_boundary = |b: Option<&u8>| !b.is_some_and(|&b| is_word_byte(b));
    let bytes = text.as_bytes();
    text.match_indices(word).any(|(start, _)| {
        is_boundary(start.checked_sub(1).and_then(|i| bytes.get(i)))
            && is_boundary(bytes.get(start + word.len()))
    })
}
