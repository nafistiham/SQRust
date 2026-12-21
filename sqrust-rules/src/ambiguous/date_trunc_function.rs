use super::{calls, diagnostics, foreign_calls, is_dialect, ForeignFunction};
use crate::tree::closing_bracket;
use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};

pub struct DateTruncFunction;

const FUNCTIONS: &[ForeignFunction] = &[
    ForeignFunction {
        name: "DATE_TRUNC",
        native_to: &["bigquery", "duckdb", "postgres", "snowflake"],
        message: "DATE_TRUNC() is missing from some databases, such as MySQL, SQL Server and Oracle; where it exists (PostgreSQL, DuckDB, Snowflake, BigQuery) argument order and supported units vary",
    },
    ForeignFunction {
        name: "DATE_FORMAT",
        native_to: &["mysql"],
        message: "DATE_FORMAT() is MySQL-specific; use TO_CHAR() (Oracle/PostgreSQL) or FORMAT() (SQL Server) for formatting dates",
    },
];

const TRUNC_MESSAGE: &str = "TRUNC() for date truncation is Oracle/Snowflake-specific; use DATE_TRUNC() or DATETRUNC() depending on dialect";

impl Rule for DateTruncFunction {
    fn name(&self) -> &'static str {
        "Ambiguous/DateTruncFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let mut found = foreign_calls(ctx, self.name(), FUNCTIONS);
        if !is_dialect(ctx, &["snowflake"]) {
            let truncs = calls(ctx, "TRUNC").filter(|&i| has_unit(ctx, i + 1));
            let truncs = truncs.map(|i| (ctx.tokens()[i].start, TRUNC_MESSAGE.to_string()));
            found.extend(diagnostics(ctx, self.name(), truncs.collect()));
            found.sort_by_key(|diagnostic| (diagnostic.line, diagnostic.col));
        }
        found
    }
}

/// True if the last argument is a string, such as the `'MONTH'` that makes
/// `TRUNC` work on a date. For a number it is a count of digits.
fn has_unit(ctx: &FileContext, open: usize) -> bool {
    let tokens = ctx.tokens();
    let Some(close) = closing_bracket(&ctx.source, tokens, open) else {
        return false;
    };
    matches!(
        &tokens[open..close],
        [.., comma, unit] if comma.is_symbol(&ctx.source, ',') && unit.kind == TokenKind::String
    )
}
