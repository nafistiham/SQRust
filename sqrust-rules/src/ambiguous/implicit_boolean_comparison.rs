use super::{diagnostics, is_keyword};
use sqrust_core::{Diagnostic, FileContext, Rule, Token, TokenKind};

pub struct ImplicitBooleanComparison;

const MESSAGE: &str = "Comparing to TRUE/FALSE is redundant and dialect-specific; use the expression directly or add IS TRUE / IS FALSE";

impl Rule for ImplicitBooleanComparison {
    fn name(&self) -> &'static str {
        "Ambiguous/ImplicitBooleanComparison"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        let is_boolean = |i: usize| {
            tokens.get(i).is_some_and(|token| {
                token.is_word(&ctx.source, "TRUE") || token.is_word(&ctx.source, "FALSE")
            })
        };
        let found = equality_checks(ctx)
            .into_iter()
            .filter(|(_, value)| is_boolean(*value))
            .map(|(operator, _)| (tokens[operator].start, MESSAGE.to_string()))
            .collect();
        diagnostics(ctx, self.name(), found)
    }
}

/// Each `=`, `!=` and `<>` that compares two values: its token and the one after
/// it. An `=` can also assign a value, as in `UPDATE t SET a = 1`, or belong to
/// an option, as in `WITH (fillfactor = 0.9)`.
pub(super) fn equality_checks(ctx: &FileContext) -> Vec<(usize, usize)> {
    const BEFORE_CONDITION: &[&str] = &[
        "WHERE",
        "ON",
        "HAVING",
        "QUALIFY",
        "WHEN",
        "SELECT",
        "BY",
        "THEN",
        "ELSE",
        "CASE",
        "IF",
        "USING",
        "PREWHERE",
        "RETURNING",
    ];
    const BEFORE_OPTION: &[&str] = &["SET", "UPDATE", "FROM", "JOIN"];
    let mut found = Vec::new();
    // Whether an `=` compares, for each bracket that is open.
    let mut compares = vec![false];
    for (i, token) in ctx.tokens().iter().enumerate() {
        if token.depth >= compares.len() {
            compares.push(!opens_options(ctx, i - 1));
        }
        compares.truncate(token.depth + 1);
        if is_keyword(ctx, i, BEFORE_CONDITION) {
            compares[token.depth] = true;
        } else if is_keyword(ctx, i, BEFORE_OPTION) || token.is_symbol(&ctx.source, ';') {
            compares[token.depth] = false;
        } else if let Some(operator) = equality_operator(ctx, token) {
            if operator != "=" || compares[token.depth] {
                found.push((i, i + operator.len()));
            }
        }
    }
    found
}

/// The operator that starts at this token, if that is a kind of equality.
fn equality_operator(ctx: &FileContext, token: &Token) -> Option<&'static str> {
    let (before, rest) = ctx.source.split_at(token.start);
    // Not the end of `<=` or `:=`, nor the start of `=>`.
    let is_part = before.ends_with(['<', '>', '!', ':', '=']) || rest.starts_with("=>");
    if token.kind != TokenKind::Symbol || is_part {
        return None;
    }
    let mut operators = ["!=", "<>", "==", "="].into_iter();
    operators.find(|operator| rest.starts_with(operator))
}

/// True for the bracket of `OPTIONS (`, `FORMAT = (` or `FROM read_csv(`, where
/// each `name = value` is an option.
fn opens_options(ctx: &FileContext, open: usize) -> bool {
    const LISTS: &[&str] = &[
        "OPTIONS",
        "WITH",
        "SET",
        "PROPERTIES",
        "TBLPROPERTIES",
        "SERDEPROPERTIES",
    ];
    let is_table_function = open >= 2 && is_keyword(ctx, open - 2, &["FROM", "JOIN"]);
    let is_list = open >= 1
        && (is_keyword(ctx, open - 1, LISTS) || ctx.tokens()[open - 1].is_symbol(&ctx.source, '='));
    is_list || is_table_function
}
