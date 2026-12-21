use sqrust_core::{line_col, Diagnostic, FileContext, Rule, Token};

pub struct UnnecessaryCaseWhen;

impl Rule for UnnecessaryCaseWhen {
    fn name(&self) -> &'static str {
        "Convention/UnnecessaryCaseWhen"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        two_way_cases(ctx)
            .iter()
            .filter_map(|case| {
                let (line, col) = line_col(&ctx.source, case.start);
                Some(Diagnostic {
                    rule: self.name(),
                    message: simplification(ctx, case)?,
                    line,
                    col,
                })
            })
            .collect()
    }
}

/// What to write instead, if the CASE turns its condition into TRUE and FALSE
/// or 1 and 0. The condition alone won't do: it can be NULL, the CASE can't.
fn simplification(ctx: &FileContext, case: &TwoWayCase) -> Option<String> {
    let literal = |tokens: &[Token]| match tokens {
        [token] => Some(token.text(&ctx.source).to_ascii_uppercase()),
        _ => None,
    };
    let value = literal(case.value)?;
    let test = match (value.as_str(), literal(case.other)?.as_str()) {
        ("TRUE" | "1", "FALSE" | "0") => "IS TRUE",
        ("FALSE" | "0", "TRUE" | "1") => "IS NOT TRUE",
        _ => return None,
    };

    let condition = super::excerpt(ctx, case.condition);
    let is_name = !condition.contains(|c: char| !c.is_alphanumeric() && c != '_' && c != '.');
    let condition = if is_name {
        condition
    } else {
        format!("({condition})")
    };
    Some(if value.parse::<u8>().is_ok() {
        format!("CASE turns a condition into 1 or 0; if a boolean will do, use {condition} {test}")
    } else {
        format!("CASE returns boolean literals; it can be simplified to {condition} {test}")
    })
}

/// `CASE WHEN condition THEN value ELSE other END`
pub(super) struct TwoWayCase<'a> {
    /// The offset of `CASE`.
    pub start: usize,
    pub condition: &'a [Token],
    pub value: &'a [Token],
    pub other: &'a [Token],
}

/// Every CASE with one WHEN, an ELSE and no operand, in order of position.
pub(super) fn two_way_cases(ctx: &FileContext) -> Vec<TwoWayCase<'_>> {
    const KEYWORDS: [&str; 5] = ["CASE", "WHEN", "THEN", "ELSE", "END"];
    let source = &ctx.source;
    let tokens = ctx.tokens();
    let mut cases = Vec::new();
    // For each CASE that is still open, where its own keywords are.
    let mut open: Vec<Vec<usize>> = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.is_word(source, "CASE") {
            open.push(Vec::new());
        }
        let Some(keywords) = open.last_mut() else {
            continue;
        };
        if KEYWORDS.iter().any(|word| token.is_word(source, word)) {
            keywords.push(i);
        }
        if !token.is_word(source, "END") {
            continue;
        }

        let keywords = open.pop().unwrap_or_default();
        let [case, when, then, other, end] = keywords[..] else {
            continue;
        };
        let has_one_condition = when == case + 1
            && tokens[then].is_word(source, "THEN")
            && tokens[other].is_word(source, "ELSE");
        if has_one_condition {
            cases.push(TwoWayCase {
                start: tokens[case].start,
                condition: &tokens[when + 1..then],
                value: &tokens[then + 1..other],
                other: &tokens[other + 1..end],
            });
        }
    }
    cases.sort_by_key(|case| case.start);
    cases
}
