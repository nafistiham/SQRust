use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct NoValuesFunction;

/// Words that tell the function in `ON DUPLICATE KEY UPDATE a = VALUES(a)` from
/// the clause in `INSERT INTO t VALUES (1)` or `FROM (VALUES (1))`.
const CLAUSES: &[&str] = &[
    "UPDATE", "SET", "INSERT", "INTO", "SELECT", "FROM", "WHERE", "WITH",
];

impl Rule for NoValuesFunction {
    fn name(&self) -> &'static str {
        "Convention/NoValuesFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let clauses = super::clauses(ctx, CLAUSES);
        super::foreign_calls(ctx, &["VALUES"])
            .filter(|&(_, i)| matches!(clauses[i], Some("UPDATE" | "SET")))
            .map(|(_, i)| {
                let (line, col) = line_col(&ctx.source, ctx.tokens()[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: "VALUES() function is MySQL-specific (used in ON DUPLICATE KEY UPDATE) — not supported in other databases".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
