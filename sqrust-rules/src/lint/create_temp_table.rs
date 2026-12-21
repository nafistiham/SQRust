use super::find_create;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule, Token};

pub struct CreateTempTable;

impl Rule for CreateTempTable {
    fn name(&self) -> &'static str {
        "Lint/CreateTempTable"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let source = &ctx.source;
        let tokens = ctx.tokens();
        let is_temp = |t: &Token| t.is_word(source, "TEMP") || t.is_word(source, "TEMPORARY");
        find_create(ctx, "TABLE")
            .into_iter()
            .filter(|&(create, table)| tokens[create..table].iter().any(is_temp))
            .map(|(create, _)| {
                let (line, col) = line_col(source, tokens[create].start);
                Diagnostic {
                    rule: self.name(),
                    message: "CREATE TEMPORARY TABLE is dialect-specific and bypasses dbt model \
                              management — use a CTE or a dbt ephemeral model instead"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
