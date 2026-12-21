use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct StatementSemicolons;

impl Rule for StatementSemicolons {
    fn name(&self) -> &'static str {
        "Layout/StatementSemicolons"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // If there are parse errors we cannot reliably determine statement
        // boundaries. A dbt model becomes a subquery or the body of a view, so
        // it must not have a semicolon.
        if !ctx.parse_errors.is_empty() || is_template(ctx) {
            return Vec::new();
        }
        let Some(last) = ctx.tokens().last() else {
            return Vec::new();
        };
        if last.is_symbol(&ctx.source, ';') {
            return Vec::new();
        }

        let (line, _) = line_col(&ctx.source, last.end);
        vec![Diagnostic {
            rule: self.name(),
            message: "SQL statement is missing a trailing semicolon".to_string(),
            line,
            col: 1,
        }]
    }
}

/// True for a dbt model or another file that Jinja turns into SQL.
pub(super) fn is_template(ctx: &FileContext) -> bool {
    ctx.source.contains("{{") || ctx.source.contains("{%")
}
