use sqrust_core::{line_col, Diagnostic, FileContext, Rule, Token};

pub struct SetOpPrecedence;

impl Rule for SetOpPrecedence {
    fn name(&self) -> &'static str {
        "Structure/SetOpPrecedence"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let source = &ctx.source;
        let is_intersect = |op: &&Token| op.is_word(source, "INTERSECT");
        let mut diags = Vec::new();

        for ops in set_operators_by_query(ctx) {
            let intersects = ops.iter().copied().filter(is_intersect).count();
            if intersects == 0 || intersects == ops.len() {
                continue;
            }
            let (line, col) = line_col(source, ops[0].start);
            diags.push(Diagnostic {
                rule: self.name(),
                message: "Mixing UNION/EXCEPT with INTERSECT without explicit parentheses is ambiguous — INTERSECT has higher precedence than UNION".to_string(),
                line,
                col,
            });
        }

        diags
    }
}

/// The set operators of the file, in source order, apart for each statement and
/// each pair of parentheses. Only operators in one group compete.
fn set_operators_by_query(ctx: &FileContext) -> Vec<Vec<&Token>> {
    let source = &ctx.source;
    let mut groups: Vec<Vec<&Token>> = vec![Vec::new()];
    // The groups of the parentheses that are open, innermost last.
    let mut outer = Vec::new();
    let mut current = 0;
    let mut previous: Option<&Token> = None;

    for token in ctx.tokens() {
        let opens = token.is_symbol(source, '(');
        if opens || token.is_symbol(source, ';') {
            if opens {
                outer.push(current);
            }
            current = groups.len();
            groups.push(Vec::new());
        } else if token.is_symbol(source, ')') {
            current = outer.pop().unwrap_or(current);
        } else if is_set_operator(source, token, previous) {
            groups[current].push(token);
        }
        previous = Some(token);
    }
    groups
}

fn is_set_operator(source: &str, token: &Token, previous: Option<&Token>) -> bool {
    // In `SELECT * EXCEPT (id)` it leaves out a column.
    let follows_star = previous.is_some_and(|p| p.is_symbol(source, '*'));
    ["UNION", "EXCEPT", "INTERSECT"]
        .iter()
        .any(|op| token.is_word(source, op))
        && !follows_star
}
