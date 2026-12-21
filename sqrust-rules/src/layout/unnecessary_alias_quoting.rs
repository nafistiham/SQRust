use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct UnnecessaryAliasQuoting;

/// SQL reserved keywords that should NOT be flagged even if they're simple
/// identifiers. Quoting these is typically intentional to avoid parser
/// ambiguity.
const RESERVED_KEYWORDS: &[&str] = &[
    "select",
    "from",
    "where",
    "group",
    "order",
    "having",
    "limit",
    "join",
    "on",
    "as",
    "by",
    "desc",
    "asc",
    "null",
    "true",
    "false",
    "not",
    "and",
    "or",
    "in",
    "is",
    "like",
    "case",
    "when",
    "then",
    "else",
    "end",
    "exists",
    "between",
    "distinct",
    "all",
    "union",
    "intersect",
    "except",
    "insert",
    "update",
    "delete",
    "create",
    "drop",
    "alter",
    "table",
    "view",
    "index",
    "with",
    "recursive",
    "set",
    "into",
    "values",
    "using",
    "natural",
    "cross",
    "inner",
    "left",
    "right",
    "full",
    "outer",
    "over",
    "partition",
    "rows",
    "range",
    "unbounded",
    "preceding",
    "following",
    "current",
    "row",
    "filter",
    "within",
    "date",
    "time",
    "timestamp",
    "year",
    "month",
    "day",
    "hour",
    "minute",
    "second",
    "interval",
    "default",
    "constraint",
    "primary",
    "key",
    "foreign",
    "references",
    "unique",
    "check",
    "comment",
    "name",
    "value",
    "status",
    "type",
    "user",
    "level",
    "position",
    "data",
    "text",
];

impl Rule for UnnecessaryAliasQuoting {
    fn name(&self) -> &'static str {
        "Layout/UnnecessaryAliasQuoting"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // Bail out if the file had parse errors — a scan of the tokens could
        // produce false positives for broken SQL.
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        ctx.tokens()
            .windows(2)
            .filter(|pair| pair[0].is_word(&ctx.source, "AS"))
            .filter_map(|pair| {
                let name = quoted_name(pair[1].text(&ctx.source))?;
                let is_unnecessary =
                    is_simple_identifier(name) && keeps_its_case(name, ctx.dialect.as_deref());
                let (line, col) = ctx.line_col(pair[1].start);
                is_unnecessary.then(|| Diagnostic {
                    rule: self.name(),
                    message: format!(
                        "Alias '{name}' is unnecessarily quoted — simple identifiers don't need quoting"
                    ),
                    line,
                    col,
                })
            })
            .collect()
    }
}

fn quoted_name(text: &str) -> Option<&str> {
    ['"', '`']
        .iter()
        .find_map(|&quote| text.strip_prefix(quote)?.strip_suffix(quote))
}

/// True if the name stays the same without quotes. Snowflake turns an unquoted
/// name into upper case, and most other databases into lower case.
fn keeps_its_case(name: &str, dialect: Option<&str>) -> bool {
    match dialect {
        Some("bigquery" | "mysql" | "duckdb") => true,
        Some("snowflake") => !name.contains(|c: char| c.is_ascii_lowercase()),
        _ => !name.contains(|c: char| c.is_ascii_uppercase()),
    }
}

/// Returns `true` if the name is a "simple" identifier that does not need
/// quoting: matches `^[a-zA-Z_][a-zA-Z0-9_]*$` and is not a reserved keyword.
fn is_simple_identifier(name: &str) -> bool {
    let is_word = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let starts_with_digit = name.starts_with(|c: char| c.is_ascii_digit());
    let is_reserved = RESERVED_KEYWORDS.contains(&name.to_ascii_lowercase().as_str());
    !name.is_empty() && is_word && !starts_with_digit && !is_reserved
}
