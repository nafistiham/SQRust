use sqrust_core::{line_col, Diagnostic, FileContext, Rule, SkipMap};

pub struct SpaceAroundBitwiseOperator;

impl Rule for SpaceAroundBitwiseOperator {
    fn name(&self) -> &'static str {
        "Layout/SpaceAroundBitwiseOperator"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_violations(&ctx.source, ctx.skip_map(), self.name())
    }
}

const BITWISE_OPS: &[u8] = &[b'&', b'|', b'^', b'~'];

fn find_violations(source: &str, skip: &SkipMap, rule_name: &'static str) -> Vec<Diagnostic> {
    if source.is_empty() {
        return Vec::new();
    }

    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut diags = Vec::new();

    for i in 0..len {
        let byte = bytes[i];
        if !BITWISE_OPS.contains(&byte) {
            continue;
        }

        if !skip.is_code(i) {
            continue;
        }

        let space_before = i == 0 || bytes[i - 1] == b' ' || bytes[i - 1] == b'\t' || bytes[i - 1] == b'\n';
        let space_after = i + 1 >= len || bytes[i + 1] == b' ' || bytes[i + 1] == b'\t' || bytes[i + 1] == b'\n';

        if !space_before || !space_after {
            let (line, col) = line_col(source, i);
            diags.push(Diagnostic {
                rule: rule_name,
                message: format!("Missing space around bitwise operator '{}'", byte as char),
                line,
                col,
            });
        }
    }

    diags
}
