use super::is_in_expression;
use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};

pub struct ArithmeticOperatorPadding;

/// Characters that form a longer operator with one next to them, as in `->`,
/// `#-` and `<->`.
const OTHER_OPERATORS: &str = "<>=!~@#^&|";

/// Keywords that an operand follows. After any other word an operator has an
/// operand on its left.
const KEYWORDS_BEFORE_OPERAND: &[&str] = &[
    "ALL",
    "AND",
    "ANY",
    "AS",
    "BETWEEN",
    "BY",
    "CASE",
    "DEFAULT",
    "DISTINCT",
    "ELSE",
    "ESCAPE",
    "FROM",
    "HAVING",
    "ILIKE",
    "IN",
    "INTERVAL",
    "INTO",
    "IS",
    "JOIN",
    "LIKE",
    "LIMIT",
    "NOT",
    "OFFSET",
    "ON",
    "OR",
    "QUALIFY",
    "RETURN",
    "RETURNING",
    "RLIKE",
    "SELECT",
    "SET",
    "SOME",
    "THEN",
    "TOP",
    "UPDATE",
    "USING",
    "VALUES",
    "WHEN",
    "WHERE",
    "WITH",
];

/// Keywords that a table name follows.
const KEYWORDS_BEFORE_TABLE: &[&str] =
    &["FROM", "INTO", "JOIN", "TABLE", "UPDATE", "USING", "VIEW"];

impl Rule for ArithmeticOperatorPadding {
    fn name(&self) -> &'static str {
        "Layout/ArithmeticOperatorPadding"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        (0..tokens.len())
            .filter(|&i| is_arithmetic(ctx, i) && !is_padded(ctx, i))
            .map(|i| {
                let (line, col) = ctx.line_col(tokens[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: format!(
                        "Arithmetic operator '{}' must be padded with spaces on both sides",
                        tokens[i].text(&ctx.source)
                    ),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// True for an arithmetic operator between two operands, so not for the sign in
/// `-1` or the wildcard in `COUNT(*)` and `t.*`.
fn is_arithmetic(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    let is = |i: usize, symbols: &str| symbols.chars().any(|c| tokens[i].is_symbol(&ctx.source, c));
    let is_wildcard = is(i, "*") && (i + 1 == tokens.len() || is(i + 1, "),"));
    is(i, "+-*/%")
        && !is_wildcard
        && has_operand_before(ctx, i)
        && !touches_symbol(ctx, i, OTHER_OPERATORS)
        && !is_exponent_sign(ctx, i)
        && !is_in_path(ctx, i)
}

/// True if a value ends right before token `i`, so an operator there is binary.
pub(super) fn has_operand_before(ctx: &FileContext, i: usize) -> bool {
    let Some(before) = i.checked_sub(1).map(|j| ctx.tokens()[j]) else {
        return false;
    };
    match before.kind {
        TokenKind::Symbol => [')', ']', '}']
            .iter()
            .any(|&c| before.is_symbol(&ctx.source, c)),
        TokenKind::Word => !KEYWORDS_BEFORE_OPERAND
            .iter()
            .any(|word| before.is_word(&ctx.source, word)),
        TokenKind::String | TokenKind::QuotedIdentifier | TokenKind::Jinja => true,
    }
}

/// True if one of `symbols` is directly before or after token `i`.
pub(super) fn touches_symbol(ctx: &FileContext, i: usize, symbols: &str) -> bool {
    let tokens = ctx.tokens();
    let is = |i: usize| symbols.chars().any(|c| tokens[i].is_symbol(&ctx.source, c));
    let touches_before = i > 0 && is(i - 1) && tokens[i - 1].end == tokens[i].start;
    let touches_after = i + 1 < tokens.len() && is(i + 1) && tokens[i].end == tokens[i + 1].start;
    touches_before || touches_after
}

/// True for the `-` of a BigQuery project, `FROM my-project.sales.orders`, and
/// the `/` of a Snowflake stage, `@stage/2024/`. A space would break them.
pub(super) fn is_in_path(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    let mut start = i;
    while start > 0
        && tokens[start - 1].end == tokens[start].start
        && tokens[start - 1].depth == tokens[i].depth
    {
        start -= 1;
    }
    match ctx.dialect.as_deref() {
        Some("snowflake") => tokens[start].is_symbol(&ctx.source, '@'),
        Some("bigquery") => start.checked_sub(1).is_some_and(|before| {
            let is_before_table = KEYWORDS_BEFORE_TABLE
                .iter()
                .any(|word| tokens[before].is_word(&ctx.source, word));
            is_before_table && !is_in_expression(ctx, before)
        }),
        _ => false,
    }
}

/// True for the sign in a number such as `1e-5`.
fn is_exponent_sign(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    let (Some(before), Some(after)) = (i.checked_sub(1).map(|j| tokens[j]), tokens.get(i + 1))
    else {
        return false;
    };
    let is_digit = |c: char| c.is_ascii_digit();
    before.end == tokens[i].start
        && after.start == tokens[i].end
        && before.text(&ctx.source).starts_with(is_digit)
        && before.text(&ctx.source).ends_with(['e', 'E'])
        && after.text(&ctx.source).starts_with(is_digit)
}

/// `//` and `**` count as one operator.
fn is_padded(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    let is_doubled = ['*', '/'].iter().any(|&c| {
        tokens[i].is_symbol(&ctx.source, c)
            && tokens
                .get(i + 1)
                .is_some_and(|next| next.is_symbol(&ctx.source, c))
    });
    let last = if is_doubled { i + 1 } else { i };
    has_spaces_around(&ctx.source, tokens[i].start, tokens[last].end)
}

/// True if there is whitespace, or the end of the file, on both sides.
pub(super) fn has_spaces_around(source: &str, start: usize, end: usize) -> bool {
    let is_space = |c: Option<char>| c.is_none_or(char::is_whitespace);
    is_space(source[..start].chars().next_back()) && is_space(source[end..].chars().next())
}
