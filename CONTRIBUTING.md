# Contributing to SQRust

Thanks for your interest. SQRust is a SQL linter written in Rust — contributions of all kinds are welcome.

## Ways to Contribute

- **Report a false positive or false negative** — open an issue with the SQL that triggers it
- **Suggest a new rule** — open an issue describing the anti-pattern and why it matters
- **Fix a bug** — pick up any open issue labeled `bug`
- **Add a rule** — see [Adding a Rule](#adding-a-rule) below

## Development Setup

```bash
git clone https://github.com/nafistiham/SQRust.git
cd SQRust
cargo test --workspace   # should be 0 failures
```

Requires a current stable Rust. No other dependencies.

## Adding a Rule

Each rule lives in one file. The pattern is always the same:

**1. Pick a category:** `convention` / `lint` / `structure` / `ambiguous` / `layout` / `capitalisation`

**2. Create the rule file:**
```
sqrust-rules/src/<category>/<rule_name>.rs
```

**3. Create the test file first (TDD):**
```
sqrust-rules/tests/<rule_name>_test.rs
```

Add `mod <rule_name>_test;` to `sqrust-rules/tests/main.rs`; all rule tests link into one binary, and a test fails if a file is not listed.

Write ≥ 13 tests. Run them — they should fail (RED). Then implement until they pass (GREEN).

**4. Register the rule:**

In `sqrust-rules/src/<category>/mod.rs`:
```rust
pub mod rule_name;
```

In `sqrust-rules/src/registry.rs`, add `Box::new(category::rule_name::RuleName)` to `rules()`. A test fails if a rule file is missing there.

Describe the rule in `docs/rules.md`, which a test compares with the list.

**5. Open a PR.** The title should follow the pattern:
```
feat(RuleName): add <short description>
```

## What a Rule Can Use

A rule should not scan strings, comments or Jinja tags by itself. `FileContext` has done it, for the selected dialect:

| Call | Gives |
|------|-------|
| `ctx.tokens()` | Words, symbols, strings and `{{ }}` tags with their bracket depth, without whitespace or comments |
| `ctx.skip_map()` | Whether a byte is code, a string, a comment or Jinja |
| `ctx.statements` | The syntax tree; empty if the file doesn't parse |
| `ctx.sql()` | The text the tree was parsed from. In a dbt model each tag has a stand-in there, at the same offset |
| `ctx.dialect` | The selected dialect, or `None` |

`line_col` turns an offset into a position. A `fix()` should list its changes and pass them to `apply_edits`, which can't damage the text around them.

If the rule contradicts another one, or asks for a style that most projects don't follow, return `false` from `enabled_by_default()`.

## Rule Template

```rust
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct MyRule;

impl Rule for MyRule {
    fn name(&self) -> &'static str {
        "Category/MyRule"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        ctx.tokens()
            .iter()
            .filter(|token| token.is_word(&ctx.source, "BAD"))
            .map(|token| {
                let (line, col) = line_col(&ctx.source, token.start);
                Diagnostic {
                    rule: self.name(),
                    message: "Say what to write instead".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
```

## Test Template

```rust
use sqrust_core::{FileContext, Rule};
use sqrust_rules::category::my_rule::MyRule;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    MyRule.check(&FileContext::from_source(sql, "test.sql"))
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(MyRule.name(), "Category/MyRule");
}

#[test]
fn violation_detected() {
    let d = check("SELECT ... bad SQL ...");
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].rule, "Category/MyRule");
}

#[test]
fn no_violation_on_valid_sql() {
    assert!(check("SELECT id FROM t").is_empty());
}
```

## Commit Style

```
feat(RuleName): add rule description
fix(RuleName): short description of fix
test(RuleName): add missing edge case
docs: update rule catalog
```

## Code Review

All PRs get a review. We check:
- ≥ 13 tests, covering both valid and invalid SQL
- No false positives on common SQL patterns
- Position reporting (line/col) is accurate
- No `unwrap()` on external input

## Questions?

Open an issue — no question is too small.
