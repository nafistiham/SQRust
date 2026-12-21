use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct StringAggSeparator;

impl Rule for StringAggSeparator {
    fn name(&self) -> &'static str {
        "Convention/StringAggSeparator"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        super::foreign_calls(ctx, &["GROUP_CONCAT", "LISTAGG"])
            .map(|(name, i)| {
                let (line, col) = line_col(&ctx.source, ctx.tokens()[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: message_for(name).to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

fn message_for(name: &str) -> &'static str {
    match name {
        "LISTAGG" => {
            "LISTAGG() is Oracle/Snowflake-specific — use STRING_AGG(col, separator) for portable string aggregation"
        }
        _ => {
            "GROUP_CONCAT() is MySQL-specific — use STRING_AGG(col, separator) for portable string aggregation (PostgreSQL, SQL Server, BigQuery)"
        }
    }
}
