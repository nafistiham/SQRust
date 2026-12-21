use crate::layout::phrase_at;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule, Token};

pub struct AlterTableAddNotNullWithoutDefault;

impl Rule for AlterTableAddNotNullWithoutDefault {
    fn name(&self) -> &'static str {
        "Lint/AlterTableAddNotNullWithoutDefault"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_unfilled_columns(ctx)
            .into_iter()
            .map(|column| {
                let (line, col) = line_col(&ctx.source, column.not_null);
                Diagnostic {
                    rule: self.name(),
                    message:
                        "Adding a NOT NULL column without DEFAULT will fail on non-empty tables"
                            .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// A column that is added as `NOT NULL` with nothing to put in existing rows.
pub(super) struct UnfilledColumn {
    /// The offset of `ADD`, or of the name if the column shares an earlier `ADD`.
    pub start: usize,
    /// The offset of `NOT NULL`.
    pub not_null: usize,
}

/// Words that give existing rows a value.
const FILLS_ROWS: &[&str] = &["DEFAULT", "GENERATED", "IDENTITY", "AUTO_INCREMENT"];

/// Words that start an action other than `ADD`.
const OTHER_ACTIONS: &[&str] = &["ALTER", "MODIFY", "CHANGE", "DROP", "RENAME", "SET"];

pub(super) fn find_unfilled_columns(ctx: &FileContext) -> Vec<UnfilledColumn> {
    let tokens = ctx.tokens();
    let starts: Vec<usize> = (0..tokens.len())
        .filter(|&i| phrase_at(ctx, i, &["ALTER", "TABLE"]))
        .collect();
    let mut found = Vec::new();
    for (n, &start) in starts.iter().enumerate() {
        let statement = &tokens[start..starts.get(n + 1).copied().unwrap_or(tokens.len())];
        let end = statement.iter().position(|t| t.is_symbol(&ctx.source, ';'));
        let statement = &statement[..end.unwrap_or(statement.len())];
        find_in_statement(&ctx.source, statement, &mut found);
    }
    found
}

/// Checks each column by itself, so the `DEFAULT` of one doesn't count for
/// another. One `ADD` can be followed by several columns.
fn find_in_statement(source: &str, statement: &[Token], found: &mut Vec<UnfilledColumn>) {
    let depth = statement[0].depth;
    let mut is_adding = false;
    for action in statement.split(|t| t.depth == depth && t.is_symbol(source, ',')) {
        let add = action
            .iter()
            .position(|t| t.depth == depth && t.is_word(source, "ADD"));
        let is_other = action
            .first()
            .is_some_and(|first| OTHER_ACTIONS.iter().any(|w| first.is_word(source, w)));
        is_adding = add.is_some() || (is_adding && !is_other);
        if !is_adding {
            continue;
        }

        let columns = &action[add.map_or(0, |i| i + 1)..];
        let mut columns_depth = depth;
        // `ADD (a INT, b INT)`, with or without `COLUMN`.
        if columns.iter().take(2).any(|t| t.is_symbol(source, '(')) {
            columns_depth += 1;
        }
        let columns = columns.split(|t| t.depth == columns_depth && t.is_symbol(source, ','));
        for (n, column) in columns.enumerate() {
            let Some(not_null) = unfilled_not_null(source, column, columns_depth) else {
                continue;
            };
            let start = match add {
                Some(add) if n == 0 => action[add].start,
                _ => column[0].start,
            };
            found.push(UnfilledColumn { start, not_null });
        }
    }
}

/// Where the column says `NOT NULL`, unless existing rows get a value for it.
fn unfilled_not_null(source: &str, column: &[Token], depth: usize) -> Option<usize> {
    // `ADD CONSTRAINT c NOT NULL x` changes a column that exists.
    if column.first()?.is_word(source, "CONSTRAINT") {
        return None;
    }
    let is_word = |token: &Token, word| token.depth == depth && token.is_word(source, word);
    if FILLS_ROWS
        .iter()
        .any(|word| column.iter().any(|token| is_word(token, word)))
    {
        return None;
    }
    column
        .windows(2)
        .find(|pair| is_word(&pair[0], "NOT") && is_word(&pair[1], "NULL"))
        .map(|pair| pair[0].start)
}
