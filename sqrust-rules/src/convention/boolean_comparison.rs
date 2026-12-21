use sqrust_core::{Diagnostic, FileContext, Rule, Token};

pub struct BooleanComparison;

impl Rule for BooleanComparison {
    fn name(&self) -> &'static str {
        "Convention/BooleanComparison"
    }

    /// `Ambiguous/ImplicitBooleanComparison` reports the same.
    fn enabled_by_default(&self) -> bool {
        false
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        find_comparisons(ctx)
            .into_iter()
            .map(|offset| {
                let (line, col) = ctx.line_col(offset);
                Diagnostic {
                    rule: self.name(),
                    message:
                        "Explicit comparison with boolean literal; use the expression directly"
                            .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// What `=` means at some point of a statement.
#[derive(Clone, Copy, Default)]
struct Scope {
    /// It compares. Otherwise it assigns, or sets an option such as those in
    /// `WITH (fillfactor = 70)`.
    compares: bool,
    /// We are in the list after `SET`, where each comma starts an assignment.
    in_set_list: bool,
}

impl Scope {
    /// The scope after the first of `tokens`.
    fn after(self, tokens: &[Token], source: &str) -> Self {
        let token = &tokens[0];
        let is_any = |words: &[&str]| words.iter().any(|word| token.is_word(source, word));
        let opens_bracket = tokens
            .get(1)
            .is_some_and(|next| next.is_symbol(source, '('));
        if is_any(&["SELECT", "WHERE", "ON", "CHECK", "VALUES", "RETURNING"]) {
            Scope {
                compares: true,
                in_set_list: false,
            }
        } else if opens_bracket && is_any(&["WITH", "OPTIONS"]) {
            Scope::default()
        } else if is_any(&["SET", "UPDATE"]) {
            Scope {
                compares: false,
                in_set_list: true,
            }
        } else if self.in_set_list && token.is_symbol(source, '=') {
            Scope {
                compares: true,
                ..self
            }
        } else if self.in_set_list && token.is_symbol(source, ',') {
            Scope {
                compares: false,
                ..self
            }
        } else {
            self
        }
    }

    /// The scope inside a bracket that opens here. In `SET a = f(b, c = TRUE)`
    /// the comma belongs to the call.
    fn inside_bracket(self) -> Self {
        Scope {
            in_set_list: self.in_set_list && !self.compares,
            ..self
        }
    }
}

/// The offset of each `=`, `!=` or `<>` that compares something with a boolean
/// literal.
fn find_comparisons(ctx: &FileContext) -> Vec<usize> {
    let source = &ctx.source;
    let tokens = ctx.tokens();
    let mut scopes: Vec<Scope> = Vec::new();
    let mut found = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        let inside = scopes.last().copied().unwrap_or_default().inside_bracket();
        scopes.resize(token.depth + 1, inside);
        let scope = scopes[token.depth];

        // The `=` of `!=`, `>=` or `:=` is no operator by itself.
        let is_second_half = i > 0
            && tokens[i - 1].end == token.start
            && ['!', '<', '>', ':']
                .iter()
                .any(|&symbol| tokens[i - 1].is_symbol(source, symbol));
        let length = operator_length(&tokens[i..], source).filter(|_| !is_second_half);
        if let Some(length) = length {
            let is_literal = tokens
                .get(i + length)
                .is_some_and(|t| t.is_word(source, "TRUE") || t.is_word(source, "FALSE"));
            if is_literal && (scope.compares || length == 2) {
                found.push(token.start);
            }
        }

        if token.is_symbol(source, ';') {
            scopes.clear();
        } else {
            scopes[token.depth] = scope.after(&tokens[i..], source);
        }
    }
    found
}

/// The number of tokens in the `=`, `!=` or `<>` that `tokens` starts with.
fn operator_length(tokens: &[Token], source: &str) -> Option<usize> {
    let is_pair = |first: char, second: char| match tokens {
        [a, b, ..] => a.is_symbol(source, first) && b.is_symbol(source, second) && a.end == b.start,
        _ => false,
    };
    if is_pair('!', '=') || is_pair('<', '>') {
        Some(2)
    } else {
        tokens.first()?.is_symbol(source, '=').then_some(1)
    }
}
