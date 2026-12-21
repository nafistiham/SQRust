use sqrust_core::{line_col, Diagnostic, FileContext, Rule, Token, TokenKind};

pub struct NoCharType;

impl Rule for NoCharType {
    fn name(&self) -> &'static str {
        "Convention/NoCharType"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        // CHAR VARYING is another way to write VARCHAR.
        let is_varying = |i: usize| {
            let next = ctx.tokens().get(i + 1);
            next.is_some_and(|token| token.is_word(&ctx.source, "VARYING"))
        };
        types(ctx, &["CHAR"])
            .into_iter()
            .filter(|&(_, i)| !is_varying(i))
            .map(|(_, i)| {
                let (line, col) = line_col(&ctx.source, ctx.tokens()[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: "CHAR type used; prefer VARCHAR for variable-length strings"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// What comes before the name of a column, parameter or variable whose type
/// follows. `(` and `,` do as well, and the `@` of a T-SQL name.
const BEFORE_NAME: &[&str] = &[
    "ADD", "CHANGE", "COLUMN", "DECLARE", "EXISTS", "IN", "INOUT", "MODIFY", "OUT",
];

/// Words that are no such name, although they can come after `ADD` or a comma.
const NOT_A_NAME: &[&str] = &["CONSTRAINT", "INDEX", "KEY", "UNIQUE"];

/// Where the types in `names` are used as a type: the name, and the index of
/// its token. Columns, functions and aliases can have the same name, as in
/// `SELECT money` or `CHAR(65)`.
pub(super) fn types(ctx: &FileContext, names: &[&'static str]) -> Vec<(&'static str, usize)> {
    let clauses = super::clauses(
        ctx,
        &["CREATE", "ALTER", "DECLARE", "SELECT", "INSERT", "VALUES"],
    );
    let is_declaration = |i: usize| {
        matches!(clauses[i], Some("CREATE" | "ALTER" | "DECLARE")) && follows_name(ctx, i)
    };
    ctx.tokens()
        .iter()
        .enumerate()
        .filter_map(|(i, token)| {
            let name = names.iter().find(|name| token.is_word(&ctx.source, name))?;
            (is_declaration(i) || is_cast_target(ctx, i)).then_some((*name, i))
        })
        .collect()
}

/// True if token `i` follows a name that is being declared.
fn follows_name(ctx: &FileContext, i: usize) -> bool {
    let source = &ctx.source;
    let before = &ctx.tokens()[..i];
    let is_any = |token: &Token, words: &[&str]| words.iter().any(|w| token.is_word(source, w));
    let starts_name = |token: &Token| {
        is_any(token, BEFORE_NAME) || ['(', ',', '@'].iter().any(|&c| token.is_symbol(source, c))
    };
    let is_name = |token: &Token| {
        token.kind != TokenKind::Symbol && !starts_name(token) && !is_any(token, NOT_A_NAME)
    };
    match before {
        [.., last] if last.is_word(source, "RETURNS") => true,
        // `ALTER COLUMN a TYPE type`, but not `CREATE TYPE name`.
        [.., previous, last] if last.is_word(source, "TYPE") => {
            !is_any(previous, &["CREATE", "ALTER", "REPLACE"])
        }
        [.., start, name] if starts_name(start) => is_name(name),
        // `CHANGE [COLUMN] old_name new_name type`
        [.., start, _, name] if is_any(start, &["CHANGE", "COLUMN"]) => is_name(name),
        _ => false,
    }
}

/// True if token `i` is the type in `CAST(a AS type)`, `CONVERT(type, a)`,
/// `CONVERT(a, type)` or `a::type`.
fn is_cast_target(ctx: &FileContext, i: usize) -> bool {
    let source = &ctx.source;
    let tokens = ctx.tokens();
    let is_colon = |token: &Token| token.is_symbol(source, ':');
    let functions: &[&str] = match &tokens[..i] {
        [.., a, b] if is_colon(a) && is_colon(b) => return true,
        [.., last] if last.is_word(source, "AS") => &["CAST", "TRY_CAST", "SAFE_CAST"],
        [.., last] if last.is_symbol(source, '(') || last.is_symbol(source, ',') => {
            &["CONVERT", "TRY_CONVERT"]
        }
        _ => return false,
    };
    let bracket = tokens[..i]
        .iter()
        .rposition(|token| token.depth < tokens[i].depth);
    let function = bracket.and_then(|open| tokens[..open].last());
    function.is_some_and(|token| functions.iter().any(|name| token.is_word(source, name)))
}
