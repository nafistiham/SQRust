use sqrust_core::{apply_edits, line_col, Diagnostic, FileContext, Rule};

pub struct SpaceAroundEquals;

impl Rule for SpaceAroundEquals {
    fn name(&self) -> &'static str {
        "Layout/SpaceAroundEquals"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_unspaced(ctx)
            .into_iter()
            .map(|equals| {
                let (line, col) = line_col(&ctx.source, equals.offset);
                Diagnostic {
                    rule: self.name(),
                    message: "Operator '=' should have spaces on both sides".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }

    fn fix(&self, ctx: &FileContext) -> Option<String> {
        let edits: Vec<_> = find_unspaced(ctx)
            .into_iter()
            .map(|equals| {
                let text = match (equals.needs_before, equals.needs_after) {
                    (true, true) => " = ",
                    (true, false) => " =",
                    _ => "= ",
                };
                (equals.offset..equals.offset + 1, text)
            })
            .collect();
        apply_edits(&ctx.source, &edits)
    }
}

struct Unspaced {
    offset: usize,
    needs_before: bool,
    needs_after: bool,
}

/// Every plain `=` that lacks a space on one side. An `=` that is part of a
/// longer operator is left alone, since `:=` and `>=` can't be split.
fn find_unspaced(ctx: &FileContext) -> Vec<Unspaced> {
    let bytes = ctx.source.as_bytes();
    let skip = ctx.skip_map();
    let mut found = Vec::new();

    for (offset, _) in bytes.iter().enumerate().filter(|(_, b)| **b == b'=') {
        let before = offset.checked_sub(1).map(|i| bytes[i]);
        let after = bytes.get(offset + 1).copied();
        let is_compound = before.is_some_and(|b| b"!<>=:+-*/%&|^~@#".contains(&b))
            || after.is_some_and(|b| b"=>~".contains(&b));
        if !skip.is_code(offset) || is_compound {
            continue;
        }
        let needs_space = |b: Option<u8>| b.is_some_and(|b| !b.is_ascii_whitespace());
        let (needs_before, needs_after) = (needs_space(before), needs_space(after));
        if needs_before || needs_after {
            found.push(Unspaced {
                offset,
                needs_before,
                needs_after,
            });
        }
    }
    found
}
