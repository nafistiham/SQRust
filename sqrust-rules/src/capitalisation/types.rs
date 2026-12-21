use super::lowercase_words;
use crate::ambiguous::diagnostics;
use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};

/// SQL data type names that must be written in UPPERCASE.
const TYPES: &[&str] = &[
    "VARBINARY",
    "TIMESTAMP",
    "NVARCHAR",
    "SMALLINT",
    "DATETIME",
    "INTERVAL",
    "NUMERIC",
    "BOOLEAN",
    "INTEGER",
    "DECIMAL",
    "TINYINT",
    "VARCHAR",
    "DOUBLE",
    "BIGINT",
    "BINARY",
    "NCHAR",
    "FLOAT",
    "CLOB",
    "TEXT",
    "BOOL",
    "REAL",
    "DATE",
    "BLOB",
    "UUID",
    "JSONB",
    "TIME",
    "JSON",
    "CHAR",
    "ARRAY",
    "NUMBER",
    "BYTEA",
    "INT",
    "BIT",
];

pub struct Types;

impl Rule for Types {
    fn name(&self) -> &'static str {
        "Capitalisation/Types"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let found = lowercase_words(ctx, TYPES)
            .filter(|(i, _)| is_type(ctx, *i))
            .map(|(i, name)| {
                let token = &ctx.tokens()[i];
                let word = token.text(&ctx.source);
                (
                    token.start,
                    format!("Data type '{word}' should be '{name}'"),
                )
            });
        diagnostics(ctx, self.name(), found.collect())
    }
}

/// True if token `i` is where a type is expected. Many types share their name
/// with columns, as in `SELECT date, time FROM t`.
fn is_type(ctx: &FileContext, i: usize) -> bool {
    has_value(ctx, i)
        || is_cast(ctx, i)
        || is_defined_type(ctx, i)
        || is_one_of(ctx, i.checked_sub(1), &["TYPE", "RETURNS"])
}

fn is_one_of(ctx: &FileContext, i: Option<usize>, words: &[&str]) -> bool {
    let token = i.and_then(|i| ctx.tokens().get(i));
    token.is_some_and(|token| words.iter().any(|word| token.is_word(&ctx.source, word)))
}

fn is_symbol(ctx: &FileContext, i: Option<usize>, symbol: char) -> bool {
    let token = i.and_then(|i| ctx.tokens().get(i));
    token.is_some_and(|token| token.is_symbol(&ctx.source, symbol))
}

/// `date '2024-01-01'` or `interval 1 day`.
fn has_value(ctx: &FileContext, i: usize) -> bool {
    let Some(next) = ctx.tokens().get(i + 1) else {
        return false;
    };
    let starts_number = |c: char| c.is_ascii_digit() || matches!(c, '-' | '(');
    let is_amount =
        next.kind == TokenKind::Jinja || next.text(&ctx.source).starts_with(starts_number);
    next.kind == TokenKind::String || (is_one_of(ctx, Some(i), &["INTERVAL"]) && is_amount)
}

/// `x::date`, `CAST(x AS date)` or `CAST(x AS array<date>)`.
fn is_cast(ctx: &FileContext, i: usize) -> bool {
    let before = |n| i.checked_sub(n);
    let is_double_colon = is_symbol(ctx, before(1), ':') && is_symbol(ctx, before(2), ':');
    let is_element =
        is_symbol(ctx, before(1), '<') && is_one_of(ctx, before(2), &["ARRAY", "MAP", "STRUCT"]);
    let is_target = || {
        let function = opening_bracket(ctx, i).and_then(|open| open.checked_sub(1));
        is_one_of(ctx, function, &["CAST", "TRY_CAST", "SAFE_CAST"])
    };
    is_double_colon || is_element || (is_one_of(ctx, before(1), &["AS"]) && is_target())
}

/// `CREATE TABLE t (a date)` or `ALTER TABLE t ADD COLUMN a date`: the type
/// comes right after the name of a column.
fn is_defined_type(ctx: &FileContext, i: usize) -> bool {
    const BEFORE_NAME: &[&str] = &["ADD", "COLUMN", "EXISTS", "MODIFY", "DECLARE"];
    const NOT_A_NAME: &[&str] = &["COLUMN", "CONSTRAINT", "IF", "INDEX", "KEY", "SELECT"];
    let name = i.checked_sub(1);
    let before = i.checked_sub(2);
    let is_name = name.is_some_and(|name| ctx.tokens()[name].kind != TokenKind::Symbol)
        && !is_one_of(ctx, name, NOT_A_NAME);
    if !is_name {
        return false;
    }
    let is_in_list = is_symbol(ctx, before, '(') || is_symbol(ctx, before, ',');
    is_one_of(ctx, before, BEFORE_NAME)
        || (is_in_list && opening_bracket(ctx, i).is_some_and(|open| defines_columns(ctx, open)))
}

/// The bracket around token `i`.
fn opening_bracket(ctx: &FileContext, i: usize) -> Option<usize> {
    let tokens = ctx.tokens();
    tokens[..i]
        .iter()
        .rposition(|token| token.depth < tokens[i].depth)
}

/// True for the bracket in `CREATE TABLE IF NOT EXISTS s.t (` and
/// `CREATE FUNCTION f(`.
fn defines_columns(ctx: &FileContext, open: usize) -> bool {
    let mut i = open.checked_sub(1);
    while is_symbol(ctx, i.and_then(|i| i.checked_sub(1)), '.') {
        i = i.and_then(|i| i.checked_sub(2));
    }
    let mut before = i.and_then(|i| i.checked_sub(1));
    while is_one_of(ctx, before, &["IF", "NOT", "EXISTS"]) {
        before = before.and_then(|i| i.checked_sub(1));
    }
    is_one_of(ctx, before, &["TABLE", "FUNCTION", "PROCEDURE"])
}
