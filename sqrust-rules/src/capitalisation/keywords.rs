use super::lowercase_words;
use crate::ambiguous::diagnostics;
use sqrust_core::{Diagnostic, FileContext, Rule};

/// SQL reserved keywords that must be written in UPPERCASE. `NULL` is left to
/// `Capitalisation/Literals`.
const KEYWORDS: &[&str] = &[
    "SELECT",
    "FROM",
    "WHERE",
    "JOIN",
    "LEFT",
    "RIGHT",
    "INNER",
    "OUTER",
    "FULL",
    "CROSS",
    "ON",
    "AND",
    "OR",
    "NOT",
    "IN",
    "LIKE",
    "IS",
    "AS",
    "BY",
    "HAVING",
    "UNION",
    "ALL",
    "DISTINCT",
    "LIMIT",
    "OFFSET",
    "WITH",
    "CASE",
    "WHEN",
    "THEN",
    "ELSE",
    "END",
    "GROUP",
    "ORDER",
    "ASC",
    "DESC",
    "INSERT",
    "UPDATE",
    "DELETE",
    "CREATE",
    "DROP",
    "ALTER",
    "TABLE",
    "INDEX",
    "VIEW",
    "SET",
    "INTO",
    "VALUES",
    "EXISTS",
    "BETWEEN",
    "OVER",
    "PARTITION",
    "USING",
    "NATURAL",
    "LATERAL",
    "RECURSIVE",
    "RETURNING",
    "EXCEPT",
    "INTERSECT",
    "FILTER",
];

pub struct Keywords;

impl Rule for Keywords {
    fn name(&self) -> &'static str {
        "Capitalisation/Keywords"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let found = lowercase_words(ctx, KEYWORDS).map(|(i, keyword)| {
            let token = &ctx.tokens()[i];
            let word = token.text(&ctx.source);
            let message = format!("Keyword '{word}' should be UPPERCASE (use '{keyword}')");
            (token.start, message)
        });
        diagnostics(ctx, self.name(), found.collect())
    }
}
