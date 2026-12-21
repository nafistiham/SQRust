use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct TryCast;

impl Rule for TryCast {
    fn name(&self) -> &'static str {
        "Convention/TryCast"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        super::foreign_calls(ctx, &["TRY_CAST", "SAFE_CAST"])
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
        "SAFE_CAST" => {
            "SAFE_CAST() is BigQuery-specific — use CASE WHEN with validation or a dialect macro for portable error-tolerant casting"
        }
        _ => {
            "TRY_CAST() is SQL Server/Azure-specific — use CASE WHEN with validation or a dialect macro for portable error-tolerant casting"
        }
    }
}
