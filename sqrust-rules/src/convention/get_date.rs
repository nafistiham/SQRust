use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct GetDate;

impl Rule for GetDate {
    fn name(&self) -> &'static str {
        "Convention/GetDate"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        super::foreign_calls(ctx, &["GETDATE", "GETUTCDATE"])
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
        "GETUTCDATE" => {
            "GETUTCDATE() is SQL Server-specific — use CURRENT_TIMESTAMP AT TIME ZONE 'UTC' or a dialect-specific equivalent"
        }
        _ => {
            "GETDATE() is SQL Server-specific — use CURRENT_TIMESTAMP for portable current timestamp"
        }
    }
}
