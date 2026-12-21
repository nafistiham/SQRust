use super::diagnostics;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct DateArithmetic;

const MESSAGE: &str = "Date arithmetic with integer offset is database-specific \
     — use INTERVAL '1' DAY or dialect-specific functions for portability";

/// Names of columns that hold a date.
const DATE_NAMES: &[&str] = &["date", "datetime", "timestamp", "ts"];

/// Ends of such names, as in `order_date` or `created_at`. The start of a name
/// says little: `created_orders` is a count and `date_id` a key.
const DATE_SUFFIXES: &[&str] = &[
    "_date",
    "_time",
    "_timestamp",
    "_ts",
    "_at",
    "_on",
    "_created",
    "_updated",
    "_modified",
];

impl Rule for DateArithmetic {
    fn name(&self) -> &'static str {
        "Ambiguous/DateArithmetic"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        for window in ctx.tokens().windows(3) {
            let [left, operator, right] = window else {
                continue;
            };
            let is_offset =
                operator.is_symbol(&ctx.source, '+') || operator.is_symbol(&ctx.source, '-');
            let (left, right) = (left.text(&ctx.source), right.text(&ctx.source));
            let has_date_and_integer =
                (is_date(left) && is_integer(right)) || (is_integer(left) && is_date(right));
            if is_offset && has_date_and_integer {
                found.push((operator.start, MESSAGE.to_string()));
            }
        }
        diagnostics(ctx, self.name(), found)
    }
}

fn is_date(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    DATE_NAMES.contains(&name.as_str()) || DATE_SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
}

fn is_integer(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_digit())
}
