use sqrust_core::{Diagnostic, FileContext, Rule, Token};

pub struct SubqueryInJoinCondition;

impl Rule for SubqueryInJoinCondition {
    fn name(&self) -> &'static str {
        "Structure/SubqueryInJoinCondition"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        subqueries_in_join_conditions(ctx)
            .into_iter()
            .map(|subquery| {
                let (line, col) = ctx.line_col(subquery.start);
                Diagnostic {
                    rule: self.name(),
                    message: "Subquery in JOIN ON condition may prevent index use; consider pre-computing as a CTE or derived table".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// What the text between two brackets, or outside all of them, is part of.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// Anything before the ON of a join, or not near a join at all.
    Other,
    /// After JOIN, where an ON starts its condition.
    Join,
    /// The condition of a join, up to the next clause.
    Condition,
    /// Brackets inside a condition. Nothing in them ends it.
    InsideCondition,
}

/// Words that end the condition of a join. After JOIN a new one can start.
const CLAUSES: &[&str] = &[
    "APPLY",
    "WHERE",
    "GROUP",
    "HAVING",
    "QUALIFY",
    "WINDOW",
    "ORDER",
    "LIMIT",
    "OFFSET",
    "UNION",
    "INTERSECT",
    "EXCEPT",
    "SET",
    "CONFLICT",
    "DUPLICATE",
    "RETURNING",
    "SELECT",
];

/// The first word of every subquery in a JOIN ... ON condition, however deep in
/// the condition it is. Works on tokens, so joins in any statement count.
fn subqueries_in_join_conditions(ctx: &FileContext) -> Vec<&Token> {
    let source = &ctx.source;
    let tokens = ctx.tokens();
    let mut subqueries = Vec::new();
    let mut outer = Vec::new();
    let mut place = Place::Other;

    for (i, token) in tokens.iter().enumerate() {
        let is_symbol = |symbols: &[char]| symbols.iter().any(|&c| token.is_symbol(source, c));
        // The `window` of `a.window` is a column.
        let is_column = i > 0 && tokens[i - 1].is_symbol(source, '.');
        if is_symbol(&['(', '[']) {
            let first = tokens.get(i + 1);
            let subquery =
                first.filter(|t| t.is_word(source, "SELECT") || t.is_word(source, "WITH"));
            let in_condition = matches!(place, Place::Condition | Place::InsideCondition);
            outer.push(place);
            place = match (in_condition, subquery) {
                (true, None) => Place::InsideCondition,
                _ => Place::Other,
            };
            subqueries.extend(subquery.filter(|_| in_condition));
        } else if is_symbol(&[')', ']']) {
            place = outer.pop().unwrap_or(Place::Other);
        } else if place != Place::InsideCondition && !is_column {
            place = next_place(source, token, place);
        }
    }
    subqueries
}

fn next_place(source: &str, token: &Token, place: Place) -> Place {
    let ends_clause = token.is_symbol(source, ',') || token.is_symbol(source, ';');
    if token.is_word(source, "JOIN") {
        Place::Join
    } else if token.is_word(source, "ON") && place == Place::Join {
        Place::Condition
    } else if ends_clause || CLAUSES.iter().any(|word| token.is_word(source, word)) {
        Place::Other
    } else {
        place
    }
}
