use sqrust_core::{apply_edits, line_col, Diagnostic, FileContext, Rule};

pub struct NotEqual;

impl Rule for NotEqual {
    fn name(&self) -> &'static str {
        "Convention/NotEqual"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_not_equal(ctx)
            .map(|offset| {
                let (line, col) = line_col(&ctx.source, offset);
                Diagnostic {
                    rule: self.name(),
                    message: "Use '<>' instead of '!=' for ANSI SQL compatibility".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }

    fn fix(&self, ctx: &FileContext) -> Option<String> {
        let edits: Vec<_> = find_not_equal(ctx).map(|i| (i..i + 2, "<>")).collect();
        apply_edits(&ctx.source, &edits)
    }
}

/// The offset of every `!=` in code.
fn find_not_equal(ctx: &FileContext) -> impl Iterator<Item = usize> + '_ {
    ctx.source
        .match_indices("!=")
        .map(|(offset, _)| offset)
        .filter(|&offset| ctx.skip_map().is_code(offset))
}
