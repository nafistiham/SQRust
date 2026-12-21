use sqrust_core::{line_col, Diagnostic, FileContext, Rule, SkipMap};

pub struct SpaceAroundModulo;

impl Rule for SpaceAroundModulo {
    fn name(&self) -> &'static str {
        "Layout/SpaceAroundModulo"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_violations(&ctx.source, ctx.skip_map(), self.name())
    }
}

fn find_violations(source: &str, skip: &SkipMap, rule_name: &'static str) -> Vec<Diagnostic> {
    if source.is_empty() {
        return Vec::new();
    }

    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut diags = Vec::new();

    for i in 0..len {
        if bytes[i] != b'%' {
            continue;
        }

        if !skip.is_code(i) {
            continue;
        }

        let space_before = i == 0 || bytes[i - 1] == b' ' || bytes[i - 1] == b'\t';
        let space_after = i + 1 >= len || bytes[i + 1] == b' ' || bytes[i + 1] == b'\t';

        if !space_before || !space_after {
            let (line, col) = line_col(source, i);
            diags.push(Diagnostic {
                rule: rule_name,
                message: "Missing space around modulo operator '%'".to_string(),
                line,
                col,
            });
        }
    }

    diags
}
