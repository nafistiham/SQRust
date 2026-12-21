use super::lowercase_words;
use crate::ambiguous::diagnostics;
use sqrust_core::{Diagnostic, FileContext, Rule};

/// SQL built-in function names that must be written in UPPERCASE when used as
/// function calls, so with a `(` right after them.
const FUNCTIONS: &[&str] = &[
    "COUNT",
    "SUM",
    "MAX",
    "MIN",
    "AVG",
    "COALESCE",
    "NULLIF",
    "CAST",
    "CONVERT",
    "UPPER",
    "LOWER",
    "LENGTH",
    "TRIM",
    "LTRIM",
    "RTRIM",
    "SUBSTR",
    "SUBSTRING",
    "REPLACE",
    "CONCAT",
    "NOW",
    "CURRENT_DATE",
    "CURRENT_TIMESTAMP",
    "DATE_TRUNC",
    "EXTRACT",
    "ROUND",
    "FLOOR",
    "CEIL",
    "ABS",
    "MOD",
    "POWER",
    "SQRT",
    "ROW_NUMBER",
    "RANK",
    "DENSE_RANK",
    "LAG",
    "LEAD",
    "FIRST_VALUE",
    "LAST_VALUE",
    "NTH_VALUE",
    "NTILE",
    "PERCENT_RANK",
    "CUME_DIST",
    "ARRAY_AGG",
    "STRING_AGG",
    "BOOL_AND",
    "BOOL_OR",
    "VARIANCE",
    "STDDEV",
    "UNNEST",
    "GREATEST",
    "LEAST",
];

/// Functions that are usually called without brackets.
const WITHOUT_BRACKETS: &[&str] = &["CURRENT_DATE", "CURRENT_TIMESTAMP"];

pub struct Functions;

impl Rule for Functions {
    fn name(&self) -> &'static str {
        "Capitalisation/Functions"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        let mut found = Vec::new();
        for (i, name) in lowercase_words(ctx, FUNCTIONS) {
            let token = &tokens[i];
            let has_bracket = tokens
                .get(i + 1)
                .is_some_and(|next| next.start == token.end && next.is_symbol(&ctx.source, '('));
            if has_bracket || WITHOUT_BRACKETS.contains(&name) {
                let word = token.text(&ctx.source);
                let message = format!("Function '{word}' should be UPPERCASE (use '{name}')");
                found.push((token.start, message));
            }
        }
        diagnostics(ctx, self.name(), found)
    }
}
