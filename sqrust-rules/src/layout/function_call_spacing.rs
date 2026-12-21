use super::phrase_at;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct FunctionCallSpacing;

/// Built-in functions. A word that isn't listed may well be a table with a
/// column list, a type or syntax, as in `INSERT INTO users (id)`,
/// `VARCHAR (20)` and `FILTER (WHERE a)`.
const FUNCTIONS: &[&str] = &[
    // Aggregates and windows
    "ANY_VALUE",
    "APPROX_COUNT_DISTINCT",
    "ARRAY_AGG",
    "AVG",
    "BOOL_AND",
    "BOOL_OR",
    "CORR",
    "COUNT",
    "COUNTIF",
    "COUNT_IF",
    "CUME_DIST",
    "DENSE_RANK",
    "FIRST_VALUE",
    "GROUP_CONCAT",
    "LAG",
    "LAST_VALUE",
    "LEAD",
    "LISTAGG",
    "MAX",
    "MEDIAN",
    "MIN",
    "NTH_VALUE",
    "NTILE",
    "PERCENTILE_CONT",
    "PERCENTILE_DISC",
    "PERCENT_RANK",
    "RANK",
    "ROW_NUMBER",
    "STDDEV",
    "STDDEV_POP",
    "STDDEV_SAMP",
    "STRING_AGG",
    "SUM",
    "VARIANCE",
    "VAR_POP",
    "VAR_SAMP",
    // Conditions and conversions
    "CAST",
    "COALESCE",
    "CONVERT",
    "DECODE",
    "GREATEST",
    "IFF",
    "IFNULL",
    "LEAST",
    "NULLIF",
    "NVL",
    "NVL2",
    "SAFE_CAST",
    "TO_CHAR",
    "TO_DATE",
    "TO_NUMBER",
    "TO_TIMESTAMP",
    "TRY_CAST",
    // Numbers
    "ABS",
    "CEIL",
    "CEILING",
    "EXP",
    "FLOOR",
    "LN",
    "LOG",
    "MOD",
    "POWER",
    "ROUND",
    "SIGN",
    "SQRT",
    "TRUNC",
    // Text
    "CHARINDEX",
    "CONCAT",
    "CONCAT_WS",
    "INITCAP",
    "INSTR",
    "LENGTH",
    "LOWER",
    "LPAD",
    "LTRIM",
    "MD5",
    "POSITION",
    "REGEXP_EXTRACT",
    "REGEXP_LIKE",
    "REGEXP_REPLACE",
    "REGEXP_SUBSTR",
    "REPLACE",
    "REVERSE",
    "RPAD",
    "RTRIM",
    "SPLIT",
    "SPLIT_PART",
    "STRPOS",
    "SUBSTR",
    "SUBSTRING",
    "TRIM",
    "UPPER",
    // Dates
    "CURRENT_DATE",
    "CURRENT_TIMESTAMP",
    "DATEADD",
    "DATEDIFF",
    "DATE_ADD",
    "DATE_DIFF",
    "DATE_PART",
    "DATE_SUB",
    "DATE_TRUNC",
    "EXTRACT",
    "NOW",
    // Arrays and JSON
    "ARRAY_LENGTH",
    "ARRAY_SIZE",
    "GENERATE_SERIES",
    "JSON_EXTRACT",
    "JSON_VALUE",
    "OBJECT_CONSTRUCT",
    "PARSE_JSON",
    "UNNEST",
];

/// Words that a table, CTE or index name follows, even one like `rank`.
const WORDS_BEFORE_NAME: &[&str] = &[
    "AS",
    "EXISTS",
    "INDEX",
    "INTO",
    "KEY",
    "RECURSIVE",
    "REFERENCES",
    "TABLE",
    "VIEW",
    "WITH",
];

impl Rule for FunctionCallSpacing {
    fn name(&self) -> &'static str {
        "Layout/FunctionCallSpacing"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        gaps_in_function_calls(ctx)
            .filter(|gap| gap.whitespace.chars().all(|c| c == ' '))
            .map(|gap| {
                let (line, col) = ctx.line_col(gap.start);
                let function = gap.function;
                Diagnostic {
                    rule: self.name(),
                    message: format!("Function call '{function}' has a space before '(' — use '{function}(...)' without space"),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// The whitespace between the name of a function and its `(`.
pub(super) struct Gap<'a> {
    /// The name in upper case.
    pub function: String,
    pub start: usize,
    pub whitespace: &'a str,
}

pub(super) fn gaps_in_function_calls(ctx: &FileContext) -> impl Iterator<Item = Gap<'_>> {
    let tokens = ctx.tokens();
    (1..tokens.len())
        .filter(|&open| tokens[open].is_symbol(&ctx.source, '(') && is_function(ctx, open - 1))
        .map(|open| Gap {
            function: tokens[open - 1].text(&ctx.source).to_ascii_uppercase(),
            start: tokens[open - 1].end,
            whitespace: &ctx.source[tokens[open - 1].end..tokens[open].start],
        })
        .filter(|gap| !gap.whitespace.is_empty() && gap.whitespace.trim().is_empty())
}

/// True if token `i` is the name of a built-in function, going by the word
/// before it as well: `* REPLACE (a AS b)` changes a column.
fn is_function(ctx: &FileContext, i: usize) -> bool {
    let is = |i: usize, words: &[&str]| words.iter().any(|word| phrase_at(ctx, i, &[word]));
    let Some(before) = i.checked_sub(1) else {
        return is(i, FUNCTIONS);
    };
    let is_name = is(before, WORDS_BEFORE_NAME) || ctx.tokens()[before].is_symbol(&ctx.source, '.');
    let is_modifier = is(i, &["REPLACE"]) && ctx.tokens()[before].is_symbol(&ctx.source, '*');
    is(i, FUNCTIONS) && !is_name && !is_modifier
}
