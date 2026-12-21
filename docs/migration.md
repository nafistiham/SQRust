# Migrating from sqlfluff to SQRust

## Config migration

sqlfluff uses a `.sqlfluff` INI-style config file. SQRust uses `sqrust.toml`.

**sqlfluff:**

```ini
[sqlfluff]
dialect = ansi
exclude_rules = ST07, AL05

[sqlfluff:rules:LT01]
max_line_length = 120
```

**SQRust equivalent:**

```toml
[sqrust]
dialect = "ansi"   # ansi | bigquery | snowflake | duckdb | postgres | mysql

[rules]
disable = [
    "Convention/NoUsingClause",   # ST07
    "Lint/UnusedTableAlias",      # AL05
]
```

Currently, SQRust does not support per-rule configuration parameters (like `max_line_length`). This is planned for a future release.

---

## Rule name mapping

sqlfluff names rules by code, such as `ST03`. SQRust uses `Category/RuleName`, such as `Lint/UnusedCte`. The table follows sqlfluff 4.1. The rules on a line check the same thing, but not always in the same cases. A dash means that SQRust has no such rule.

### Aliasing

| sqlfluff | What it checks | SQRust |
|----------|----------------|--------|
| AL01 | Explicit `AS` for table aliases | `Convention/ExplicitAlias` |
| AL02 | Explicit `AS` for column aliases | `Convention/ExplicitColumnAlias` |
| AL03 | Expression without an alias | `Ambiguous/UnaliasedExpression` |
| AL04 | Table aliases are unique | `Ambiguous/TableAliasConflict` |
| AL05 | Unused table alias | `Lint/UnusedTableAlias` |
| AL06 | Length of table aliases | — |
| AL07 | Avoid table aliases | — |
| AL08 | Column aliases are unique | `Lint/DuplicateAlias` |
| AL09 | Column aliased to itself | `Lint/SelfAlias` |

### Ambiguous

| sqlfluff | What it checks | SQRust |
|----------|----------------|--------|
| AM01 | `DISTINCT` with `GROUP BY` | `Ambiguous/SelectDistinctWithGroupBy` |
| AM02 | `UNION` without `ALL` or `DISTINCT` | `Structure/UnionAll` |
| AM03 | Mixed `ORDER BY` directions | `Ambiguous/InconsistentOrderByDirection` |
| AM04 | Unknown number of columns | `Convention/SelectStar` |
| AM05 | Join type is explicit | `Convention/ExplicitJoinType` |
| AM06 | Column positions in `GROUP BY` and `ORDER BY` | `Ambiguous/GroupByPosition`, `Ambiguous/OrderByPosition` |
| AM07 | Set queries with different column counts | `Ambiguous/UnionColumnMismatch` |
| AM08 | Implicit cross join | `Ambiguous/JoinWithoutCondition`, `Ambiguous/ImplicitCrossJoin` |
| AM09 | `LIMIT` without `ORDER BY` | `Structure/LimitWithoutOrderBy` |

### Capitalisation

| sqlfluff | What it checks | SQRust |
|----------|----------------|--------|
| CP01 | Keywords | `Capitalisation/Keywords` |
| CP02 | Identifiers | — |
| CP03 | Functions | `Capitalisation/Functions` |
| CP04 | `NULL`, `TRUE` and `FALSE` | `Capitalisation/Literals` |
| CP05 | Data types | `Capitalisation/Types` |

### Convention

| sqlfluff | What it checks | SQRust |
|----------|----------------|--------|
| CV01 | `!=` or `<>` | `Convention/NotEqual` |
| CV02 | `COALESCE` instead of `IFNULL` or `NVL` | `Convention/Coalesce` |
| CV03 | Trailing comma in `SELECT` | `Convention/TrailingComma` |
| CV04 | How to count rows | `Convention/CountStar` |
| CV05 | `IS NULL` instead of `= NULL` | `Convention/IsNull` |
| CV06 | Statements end with a semicolon | `Layout/StatementSemicolons` |
| CV07 | Brackets around a whole statement | — |
| CV08 | `LEFT JOIN` instead of `RIGHT JOIN` | `Convention/LeftJoin` |
| CV09 | Blocked words | — |
| CV10 | Quotes around strings | `Layout/ConsistentQuoteStyle` |
| CV11 | Casting style | `Convention/ColonCast`, `Convention/CastVsConvert` |
| CV12 | Join condition in `WHERE` | `Convention/JoinConditionStyle` |

### Jinja

| sqlfluff | What it checks | SQRust |
|----------|----------------|--------|
| JJ01 | Spaces inside Jinja tags | — |

### Layout

| sqlfluff | What it checks | SQRust |
|----------|----------------|--------|
| LT01 | Spacing | `Layout/NoDoubleSpaces`, `Layout/TrailingWhitespace`, `Layout/SpaceBeforeComma`, `Layout/SingleSpaceAfterComma`, `Layout/SpaceAroundEquals` and others |
| LT02 | Indentation | `Layout/IndentationConsistency`, `Layout/TabIndentation` |
| LT03 | Operators at line breaks | `Layout/OperatorAtLineStart`, `Layout/ArithmeticOperatorAtLineEnd` |
| LT04 | Commas at line breaks | `Layout/LeadingComma` |
| LT05 | Long lines | `Layout/LongLines` |
| LT06 | Space before a function's `(` | `Layout/FunctionCallSpacing` |
| LT07 | Closing bracket of a CTE | `Layout/ClosingParenNewLine` |
| LT08 | Blank line after a CTE | `Layout/BlankLineBetweenCTEs`, `Layout/BlankLineAfterCte` |
| LT09 | One `SELECT` column per line | `Layout/SelectColumnPerLine` |
| LT10 | `DISTINCT` on the `SELECT` line | — |
| LT11 | Set operators on their own line | `Layout/SetOperatorNewLine` |
| LT12 | End of file | `Layout/TrailingNewline`, `Layout/TrailingBlankLines` |
| LT13 | Start of file | — |
| LT14 | Clauses on a new line | `Layout/ClauseOnNewLine` |
| LT15 | Too many blank lines | `Layout/MaxBlankLines` |

### References

| sqlfluff | What it checks | SQRust |
|----------|----------------|--------|
| RF01 | Reference to a table not in `FROM` | — |
| RF02 | Qualified columns when joining | `Structure/UnqualifiedColumnInJoin` |
| RF03 | Consistent qualification | `Ambiguous/InconsistentColumnReference` |
| RF04 | Keywords as identifiers | `Lint/KeywordIdentifier` |
| RF05 | Special characters in identifiers | `Layout/UnicodeIdentifiers` |
| RF06 | Unnecessary quotes | `Layout/UnnecessaryAliasQuoting` |

### Structure

| sqlfluff | What it checks | SQRust |
|----------|----------------|--------|
| ST01 | `ELSE NULL` | `Convention/UnnecessaryElseNull` |
| ST02 | Unnecessary `CASE` | `Convention/UnnecessaryCaseWhen`, `Convention/PreferCoalesceOverNullCase` |
| ST03 | Unused CTE | `Lint/UnusedCte` |
| ST04 | Nested `CASE` in `ELSE` | `Structure/NestedCaseInElse` |
| ST05 | Subquery in `FROM` or `JOIN` | `Structure/NestedSubquery` |
| ST06 | Order of `SELECT` columns | — |
| ST07 | `USING` | `Convention/NoUsingClause` |
| ST08 | `DISTINCT` with parentheses | `Convention/DistinctParenthesis` |
| ST09 | Order of tables in a join condition | — |
| ST10 | Constant condition | `Lint/WhereTautology` |
| ST11 | Unused join | `Structure/UnusedJoin` |
| ST12 | Consecutive semicolons | — |

---

## Pre-commit hook

**sqlfluff:**

```yaml
repos:
  - repo: https://github.com/sqlfluff/sqlfluff
    rev: 3.2.5
    hooks:
      - id: sqlfluff-lint
        args: [--dialect, ansi]
      - id: sqlfluff-fix
        args: [--dialect, ansi]
```

**SQRust:**

```yaml
repos:
  - repo: https://github.com/nafistiham/SQRust
    rev: v0.1.4
    hooks:
      - id: sqrust
        args: [check]
```

Key differences:
- No `--dialect` flag required (ANSI is the default)
- `sqrust fmt` for auto-fix (16 rules, mostly layout)
- The hook runs the `sqrust` on your PATH, so [install it](../README.md#install) first. `rev` picks the version of the hook, not of the binary.

---

## Differences to be aware of

**Dialect scope.** SQRust supports ANSI, BigQuery, Snowflake, DuckDB, PostgreSQL, and MySQL parsing. Set `dialect` in `sqrust.toml` or pass `--dialect` on the CLI. It decides how the file is parsed, what counts as a string or a comment, and which functions are native and so not worth a report.

**dbt models.** Both tools read a model with its Jinja in place. sqlfluff renders the template; SQRust replaces each tag with a stand-in, keeps the first branch of an `if`, and needs neither dbt nor Python. It can't see SQL that a macro writes.

**Auto-fix scope.** sqlfluff's `--fix` covers many rule categories. SQRust's `fmt` command fixes 16 rules: spacing, blank lines, line endings and a few conventions such as `= NULL`.

**Rule parameters.** sqlfluff rules can be tuned per-project (e.g. `max_line_length = 120`). SQRust v0.1 does not support per-rule parameters — all rules use built-in defaults. This is planned for a future release.

**Rule coverage.** SQRust has 330 rules vs sqlfluff's 73 (v4.1.0). Some SQRust rules have no sqlfluff equivalent. Some sqlfluff rules have no SQRust equivalent yet — if you depend on a specific rule, check [docs/rules.md](rules.md) or open an issue.

---

## Getting help

If you're migrating a large project and hit issues, open a GitHub issue with your `.sqlfluff` config. We can help map the rules manually.

GitHub: https://github.com/nafistiham/SQRust
