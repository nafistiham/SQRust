use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct PreferAnsiTrim;

impl Rule for PreferAnsiTrim {
    fn name(&self) -> &'static str {
        "Convention/PreferAnsiTrim"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // These two don't accept TRIM(LEADING ... FROM ...).
        if matches!(ctx.dialect.as_deref(), Some("bigquery" | "snowflake")) {
            return Vec::new();
        }

        super::foreign_calls(ctx, &["LTRIM", "RTRIM"])
            .filter_map(|(name, i)| {
                let (line, col) = line_col(&ctx.source, ctx.tokens()[i].start);
                Some(Diagnostic {
                    rule: self.name(),
                    message: format!(
                        "{name}() is non-standard; use {} for portable SQL",
                        standard_form(ctx, name, i)?
                    ),
                    line,
                    col,
                })
            })
            .collect()
    }
}

/// The same trim in standard SQL, or `None` if token `call` has an unexpected
/// number of arguments.
fn standard_form(ctx: &FileContext, name: &str, call: usize) -> Option<String> {
    let side = if name == "LTRIM" {
        "LEADING"
    } else {
        "TRAILING"
    };
    let arguments = super::arguments(ctx, call)?;
    let (text, characters) = match arguments[..] {
        [text] if !text.is_empty() => (text, "' '".to_string()),
        [text, characters] => (text, super::excerpt(ctx, characters)),
        _ => return None,
    };
    let text = super::excerpt(ctx, text);
    Some(format!("TRIM({side} {characters} FROM {text})"))
}
