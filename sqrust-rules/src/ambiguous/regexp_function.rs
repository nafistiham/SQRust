use super::{calls, diagnostics, is_dialect};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct RegexpFunction;

/// Each function, with the dialects that have it.
const FUNCTIONS: &[(&str, &[&str])] = &[
    ("REGEXP_LIKE", &["mysql", "postgres", "snowflake"]),
    ("REGEXP_CONTAINS", &["bigquery"]),
    ("REGEXP_EXTRACT", &["bigquery", "duckdb"]),
    ("REGEXP_MATCH", &["postgres"]),
    ("REGEXP_MATCHES", &["duckdb", "postgres"]),
    (
        "REGEXP_SUBSTR",
        &["bigquery", "mysql", "postgres", "snowflake"],
    ),
    (
        "REGEXP_INSTR",
        &["bigquery", "mysql", "postgres", "snowflake"],
    ),
    ("REGEXP_COUNT", &["postgres", "snowflake"]),
    (
        "REGEXP_REPLACE",
        &["bigquery", "duckdb", "mysql", "postgres", "snowflake"],
    ),
    ("REGEXP_SPLIT_TO_ARRAY", &["duckdb", "postgres"]),
];

impl Rule for RegexpFunction {
    fn name(&self) -> &'static str {
        "Ambiguous/RegexpFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        for (name, native_to) in FUNCTIONS {
            if !is_dialect(ctx, native_to) {
                found.extend(calls(ctx, name).map(|i| (ctx.tokens()[i].start, message(name))));
            }
        }
        if !is_dialect(ctx, &["mysql", "snowflake"]) {
            let operators = ctx
                .tokens()
                .iter()
                .filter(|token| token.is_word(&ctx.source, "RLIKE"));
            found.extend(operators.map(|token| (token.start, message("RLIKE"))));
        }
        diagnostics(ctx, self.name(), found)
    }
}

fn message(name: &str) -> String {
    format!(
        "{name} is dialect-specific regexp syntax — different databases use \
         different regexp functions with inconsistent behavior; consider \
         abstracting via a dbt macro"
    )
}
