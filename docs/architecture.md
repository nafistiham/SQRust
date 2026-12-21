# SQRust — Architecture

## Overview

SQRust is a SQL linter written in Rust. It parses SQL files, walks the AST, and applies 330 lint rules in a single parallel pass. The design follows the same core insight as Ruff: do everything in one compiled pass rather than interpreting rules in a slow runtime.

```
sqrust check models/
      │
      ├── Config::load()          Walk up from path to find sqrust.toml
      │
      ├── File discovery          Glob .sql files, apply exclude patterns
      │
      ├── rayon par_iter()        One thread per file
      │    │
      │    ├── FileContext::from_source()   Scan, stand in for Jinja, parse
      │    │
      │    └── for rule in rules            Apply all enabled rules
      │         ├── AST rules    walk Statement tree
      │         └── Text rules   read the shared token list
      │
      └── Collect + sort diagnostics, print output
```

---

## Workspace layout

```
sqrust-core/       Rule trait, Diagnostic, FileContext, Config
sqrust-rules/      One file per rule (330 rules across 6 categories)
sqrust-cli/        Binary: argument parsing, file walking, output
```

### sqrust-core

The minimal shared library. Nothing here imports from `sqrust-rules` or `sqrust-cli`.

**`lib.rs`** defines three public types:

```rust
pub struct Diagnostic {
    pub rule: &'static str,
    pub message: String,
    pub line: usize,   // 1-indexed
    pub col: usize,    // 1-indexed
}

pub struct FileContext {
    pub path: PathBuf,
    pub source: String,
    pub statements: Vec<Statement>,   // parsed AST
    pub parse_errors: Vec<String>,
    pub dialect: Option<String>,
    // skip_map(), tokens() and sql(): see below
}

pub trait Rule: Send + Sync {
    fn name(&self) -> &'static str;
    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic>;
    fn enabled_by_default(&self) -> bool { true }
    fn fix(&self, _ctx: &FileContext) -> Option<String> { None }
}
```

**`scan.rs`** tells code from strings, quoted names, comments and Jinja tags, following the selected dialect: `$$` strings, backslash escapes, `#` comments, nested comments. `FileContext` runs it once per file. `skip_map()` answers what a byte belongs to, and `tokens()` lists the words, symbols and strings with their bracket depth.

**`jinja.rs`** makes a dbt model parseable. Each tag is replaced by text of the same length, so an offset is valid in both texts: a name for `{{ ref('orders') }}`, spaces for `{% if %}`. Only the first branch of an `if` is kept. `sql()` returns the result. Rules that look up a name from the syntax tree have to search there.

**`config.rs`** implements `Config::load(path)` — walks up the directory tree from the linted path to find `sqrust.toml`. If no config file is found, all rules are enabled with no exclusions.

### sqrust-rules

Each rule lives in its own file: `src/<category>/<rule_name>.rs`. The file implements a struct and the `Rule` trait on it.

Rule categories: `ambiguous`, `capitalisation`, `convention`, `layout`, `lint`, `structure`.

### sqrust-cli

The `main.rs` binary handles:
- `sqrust check <path>` — lint files
- `sqrust fmt <path>` — auto-fix layout violations
- `sqrust rules` — browse and toggle rules

---

## Two rule types

### AST rules

Walk the `sqlparser-rs` `Statement` tree. These are clean and precise — they can't fire on SQL inside string literals because the parser already stripped those.

Example:

```rust
// Convention/SelectStar — detect SELECT *
fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for stmt in &ctx.statements {
        if let Statement::Query(q) = stmt {
            // walk SELECT items looking for Wildcard
        }
    }
    diags
}
```

### Text-scan rules

Do byte-level scanning of the raw SQL source. Needed for layout rules where whitespace and formatting information is not preserved in the AST.

The key challenge: text patterns must not fire inside strings, comments or templates. Rules get this from `ctx.tokens()` and `ctx.skip_map()` and never scan for quotes themselves.

Example:

```rust
// Convention/NotEqual — every `!=` in code
ctx.source
    .match_indices("!=")
    .filter(|(offset, _)| ctx.skip_map().is_code(*offset))
```

### Fixes

`sqrust fmt` applies the `fix()` of each enabled rule in turn. A fix lists byte ranges with their new text, and `apply_edits` builds the result. Before writing, `fmt` checks that the file still parses, and that every string, quoted name and Jinja tag is unchanged. If either fails, the file is left alone and the exit code is 1.

---

## Parallelism

File-level parallelism via `rayon`. Each file is processed independently:

```rust
let results: Vec<Vec<Diagnostic>> = files
    .par_iter()
    .map(|path| check_file(path, &rules, &config))
    .collect();
```

Rules within a file are applied sequentially. Each gets the same read-only `&FileContext` and produces a `Vec<Diagnostic>`.

---

## Configuration

`sqrust.toml` is discovered by walking up from the linted path. Config affects two things:

1. **File exclusion** — `[sqrust] exclude = ["dbt_packages/**"]` — glob patterns applied to each file path before linting
2. **Rule selection** — `[rules] disable` lists rules to skip, and `[rules] enable` turns on rules that are off by default

Config is loaded once per `sqrust` invocation and passed as a shared reference to all threads.

The `[rules] select` / `[rules] ignore` (Ruff-style allowlist) fields are reserved for v0.2.0. The parser rejects them with a clear error today (`#[serde(deny_unknown_fields)]`).

---

## Output format

Default: one line per violation, sorted by file path then line number.

```
models/orders.sql:12:5: [Convention/SelectStar] Avoid SELECT *; list columns explicitly
```

JSON output: `sqrust check --format json` — available since v0.1.1.

---

## Rule registration

All 330 rules are listed in `sqrust-rules/src/registry.rs`, and `sqrust_rules::rules()` returns them as a `Vec<Box<dyn Rule>>`. Adding a new rule requires:

1. Create `sqrust-rules/src/<category>/<rule_name>.rs`
2. `impl Rule for <RuleName>`
3. Add to `mod.rs` in the category
4. Add to the list in `registry.rs`; a test fails if a rule file is missing there

---

## Dependencies

| Crate | Purpose |
|-------|---------|
| `sqlparser` | SQL parsing — produces the AST |
| `rayon` | File-level parallelism |
| `clap` | CLI argument parsing |
| `toml` + `serde` | `sqrust.toml` config deserialization |
| `toml_edit` | Comment-preserving edits for `sqrust rules --enable/--disable` |
| `serde_json` | `--format json` output |
| `glob` | Exclude pattern matching |
| `walkdir` | Directory traversal during file discovery |

---

## Performance profile

Benchmark numbers live in one place — the [README](../README.md#why-sqrust) — so they cannot
drift out of sync between documents. Summary: SQRust finishes ahead of sqruff and roughly two
orders of magnitude ahead of sqlfluff on the same corpora, in the same ANSI mode, measured with
hyperfine.

Parse time dominates at this scale — `sqlparser-rs` is the bottleneck, not rule evaluation. The speed gap over `sqruff` is partly explained by the rule count difference (330 vs 62) and partly by text-scan rules doing more byte-level work.
