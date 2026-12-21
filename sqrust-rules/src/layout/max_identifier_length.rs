use sqrust_core::{Diagnostic, FileContext, Rule, Token, TokenKind};

pub struct MaxIdentifierLength {
    pub max_length: usize,
}

impl Default for MaxIdentifierLength {
    fn default() -> Self {
        MaxIdentifierLength { max_length: 30 }
    }
}

impl Rule for MaxIdentifierLength {
    fn name(&self) -> &'static str {
        "Layout/MaxIdentifierLength"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let max = self.max_length;
        let mut diags = Vec::new();
        for token in ctx.tokens() {
            for name in names_in(token, &ctx.source) {
                let length = name.chars().count();
                if length <= max {
                    continue;
                }
                let (line, col) = ctx.line_col(token.start);
                diags.push(Diagnostic {
                    rule: self.name(),
                    message: format!(
                        "Identifier '{name}' is {length} characters long; maximum is {max}"
                    ),
                    line,
                    col,
                });
            }
        }
        diags
    }
}

/// The identifiers a token holds. BigQuery can have a whole path in one pair of
/// backticks, `project.dataset.table`, and then the limit is for each part.
fn names_in<'a>(token: &Token, source: &'a str) -> Vec<&'a str> {
    let text = token.text(source);
    match token.kind {
        TokenKind::Word if is_keyword(text) || text.starts_with(|c: char| c.is_ascii_digit()) => {
            Vec::new()
        }
        TokenKind::Word => vec![text],
        // How long `"{{ target.database }}"` gets is only known after dbt ran.
        TokenKind::QuotedIdentifier if text.contains('{') => Vec::new(),
        TokenKind::QuotedIdentifier if text.starts_with('`') => {
            text.trim_matches('`').split('.').collect()
        }
        TokenKind::QuotedIdentifier => vec![text.trim_matches('"')],
        TokenKind::String | TokenKind::Symbol | TokenKind::Jinja => Vec::new(),
    }
}

fn is_keyword(s: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "SELECT",
        "FROM",
        "WHERE",
        "JOIN",
        "INNER",
        "LEFT",
        "RIGHT",
        "FULL",
        "OUTER",
        "ON",
        "AND",
        "OR",
        "NOT",
        "IN",
        "IS",
        "NULL",
        "AS",
        "BY",
        "GROUP",
        "ORDER",
        "HAVING",
        "LIMIT",
        "OFFSET",
        "UNION",
        "ALL",
        "DISTINCT",
        "INSERT",
        "INTO",
        "UPDATE",
        "SET",
        "DELETE",
        "CREATE",
        "TABLE",
        "ALTER",
        "DROP",
        "WITH",
        "CASE",
        "WHEN",
        "THEN",
        "ELSE",
        "END",
        "EXISTS",
        "BETWEEN",
        "LIKE",
        "ASC",
        "DESC",
        "PRIMARY",
        "KEY",
        "FOREIGN",
        "REFERENCES",
        "INDEX",
        "VIEW",
        "CROSS",
        "NATURAL",
        "USING",
        "VALUES",
        "DEFAULT",
        "CONSTRAINT",
        "UNIQUE",
        "CHECK",
        "RETURNS",
        "RETURN",
        "BEGIN",
        "COMMIT",
        "ROLLBACK",
        "TRANSACTION",
        "TRUE",
        "FALSE",
        "EXCEPT",
        "INTERSECT",
        "RECURSIVE",
        "LATERAL",
        "REPLACE",
        "IF",
        "COUNT",
        "SUM",
        "AVG",
        "MIN",
        "MAX",
        "ABS",
        "YEAR",
        "MONTH",
        "DAY",
        "UPPER",
        "LOWER",
        "LENGTH",
        "TRIM",
        "COALESCE",
        "NULLIF",
        "CAST",
        "CONVERT",
        "SUBSTRING",
        "CONCAT",
        "REPLACE",
        "OVER",
        "PARTITION",
        "ROWS",
        "RANGE",
        "UNBOUNDED",
        "PRECEDING",
        "FOLLOWING",
        "CURRENT",
        "ROW",
    ];
    KEYWORDS.iter().any(|k| k.eq_ignore_ascii_case(s))
}
