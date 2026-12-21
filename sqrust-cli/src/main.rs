mod config_edit;

use clap::{Parser, Subcommand};
use rayon::prelude::*;
use serde::Serialize;
use sqrust_core::Config;
use sqrust_core::{FileContext, Rule};
use sqrust_rules::rules;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process;
use walkdir::WalkDir;

/// How often `fmt` runs all fixes on one file. Two passes are enough for nearly
/// every file; the limit only guards against fixes that undo each other.
const MAX_FMT_PASSES: usize = 5;

#[derive(Serialize)]
struct JsonViolation {
    file: String,
    line: usize,
    col: usize,
    rule: String,
    message: String,
    /// "error" for parse failures, "warning" for all lint violations.
    severity: &'static str,
}

#[derive(Parser)]
#[command(name = "sqrust", version, about = "Fast SQL linter and formatter")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Check SQL files for lint violations
    Check {
        #[arg(value_name = "PATH", default_value = ".")]
        paths: Vec<PathBuf>,
        /// Output format: "text" (default) or "json"
        #[arg(long, value_name = "FORMAT", default_value = "text")]
        format: String,
        /// SQL dialect to use for parsing. Overrides sqrust.toml.
        /// Valid values: ansi, bigquery, snowflake, duckdb, postgres, mysql
        #[arg(long, value_name = "DIALECT")]
        dialect: Option<String>,
    },
    /// Format SQL files (auto-fix violations)
    Fmt {
        #[arg(value_name = "PATH", default_value = ".")]
        paths: Vec<PathBuf>,
        /// SQL dialect to use for parsing. Overrides sqrust.toml.
        /// Valid values: ansi, bigquery, snowflake, duckdb, postgres, mysql
        #[arg(long, value_name = "DIALECT")]
        dialect: Option<String>,
        /// Report which files would change without writing them.
        /// Exits 1 if any file needs formatting.
        #[arg(long)]
        check: bool,
    },
    /// List all rules and their enabled/disabled status
    Rules {
        /// Filter by category (e.g. Convention, Layout, Lint)
        #[arg(long, value_name = "CATEGORY")]
        category: Option<String>,
        /// Enable a rule — removes it from the disable list in sqrust.toml
        #[arg(long, value_name = "RULE", conflicts_with = "disable")]
        enable: Option<String>,
        /// Disable a rule — adds it to the disable list in sqrust.toml
        #[arg(long, value_name = "RULE")]
        disable: Option<String>,
    },
}

/// Returns `Err` with a user-facing message if `format` is not a known value.
/// Without this, `--format jsonl` silently produces text output and any
/// script parsing the result breaks with no signal.
fn validate_format(format: &str) -> Result<(), String> {
    match format {
        "text" | "json" => Ok(()),
        _ => Err(format!(
            "unknown format '{}'. Valid values: text, json",
            format
        )),
    }
}

/// Returns `Err` with a user-facing message if `dialect` is not a known value.
fn validate_dialect(dialect: &str) -> Result<(), String> {
    match dialect {
        "ansi" | "bigquery" | "snowflake" | "duckdb" | "postgres" | "postgresql" | "mysql" => {
            Ok(())
        }
        _ => Err(format!(
            "unknown dialect '{}'. Valid values: ansi, bigquery, snowflake, duckdb, postgres, postgresql, mysql",
            dialect
        )),
    }
}

/// True for dot-directories and dot-files below the walk root (`.git`,
/// `.claude`, ...). The root itself is never hidden, so `sqrust check .`
/// still works.
fn is_hidden(entry: &walkdir::DirEntry) -> bool {
    entry.depth() > 0
        && entry
            .file_name()
            .to_str()
            .is_some_and(|s| s.starts_with('.'))
}

/// True if no file under `dir` can ever be linted, so the walker can skip
/// descending into it entirely.
///
/// Without this the whole tree is traversed and excludes are applied only
/// afterwards — meaning a `target/**` exclude still costs a full stat walk of
/// every build artifact.
fn dir_is_pruned(dir: &Path, exclude: &[String]) -> bool {
    if exclude.is_empty() {
        return false;
    }
    for pattern_str in exclude {
        // Only `target/**` and `target/*` unambiguously mean "nothing under
        // target". A bare `target` is left to per-file filtering so pruning
        // never widens what a pattern excludes.
        let Some(base) = pattern_str
            .strip_suffix("/**")
            .or_else(|| pattern_str.strip_suffix("/*"))
        else {
            continue;
        };
        // A wildcard in the prefix still gets per-file filtering, which stays
        // correct either way.
        if base.is_empty() || base.contains('*') || base.contains('?') {
            continue;
        }
        if matches_any_glob(dir, &[base.to_string()]) {
            return true;
        }
    }
    false
}

fn collect_sql_files(paths: &[PathBuf], config: &Config) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for path in paths {
        if path.is_file() {
            let identity = path
                .canonicalize()
                .map_err(|e| format!("Cannot resolve {}: {}", path.display(), e))?;
            if seen.insert(identity) {
                files.push(path.clone());
            }
            continue;
        }
        let walker = WalkDir::new(path).into_iter().filter_entry(|e| {
            if is_hidden(e) {
                return false;
            }
            !(e.file_type().is_dir()
                && e.depth() > 0
                && dir_is_pruned(&config.path_in_project(e.path()), &config.sqrust.exclude))
        });
        for entry in walker {
            let entry = entry.map_err(|e| format!("Cannot discover SQL files: {}", e))?;
            let p = entry.path().to_path_buf();
            if p.is_file() && p.extension().is_some_and(|ext| ext == "sql") {
                let identity = p
                    .canonicalize()
                    .map_err(|e| format!("Cannot resolve {}: {}", p.display(), e))?;
                if seen.insert(identity) {
                    files.push(p);
                }
            }
        }
    }
    Ok(files)
}

/// Match a path against a list of glob patterns (full path and all suffixes).
fn matches_any_glob(path: &Path, patterns: &[String]) -> bool {
    if patterns.is_empty() {
        return false;
    }
    // Patterns are written with `/`, on Windows too.
    let path_str = path
        .to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/");
    let suffix_starts: Vec<usize> = path_str.match_indices('/').map(|(i, _)| i + 1).collect();

    for pattern_str in patterns {
        let Ok(pattern) = glob::Pattern::new(pattern_str) else {
            continue;
        };
        if pattern.matches(&path_str) {
            return true;
        }
        for &start in &suffix_starts {
            if pattern.matches(&path_str[start..]) {
                return true;
            }
        }
    }
    false
}

/// Patterns that cannot be read, which would otherwise match nothing.
fn pattern_warnings(config: &Config) -> Vec<String> {
    let settings = &config.sqrust;
    [
        ("include", &settings.include),
        ("exclude", &settings.exclude),
    ]
    .into_iter()
    .flat_map(|(key, patterns)| patterns.iter().map(move |pattern| (key, pattern)))
    .filter_map(|(key, pattern)| {
        let error = glob::Pattern::new(pattern).err()?;
        Some(format!(
            "`{key}` lists '{pattern}', which is not a valid pattern: {error}"
        ))
    })
    .collect()
}

/// Returns true if the path matches any of the exclude glob patterns.
fn is_excluded(path: &Path, exclude: &[String]) -> bool {
    matches_any_glob(path, exclude)
}

/// Returns true if the path is covered by the include list.
/// When include is empty, all paths are included (opt-in behaviour).
fn is_included(path: &Path, include: &[String]) -> bool {
    if include.is_empty() {
        return true;
    }
    matches_any_glob(path, include)
}

/// Print to stdout in one go. A closed pipe, as in `sqrust rules | head`, ends
/// the program quietly; `println!` would panic.
fn print_output(text: &str) {
    if let Err(e) = std::io::stdout().write_all(text.as_bytes()) {
        if e.kind() != std::io::ErrorKind::BrokenPipe {
            eprintln!("sqrust: cannot write output: {}", e);
        }
        process::exit(2);
    }
}

/// The position a parser message ends with, as in `... at Line: 3, Column: 48`,
/// or the start of the file.
fn parse_error_position(message: &str) -> (usize, usize) {
    let number_after = |label: &str| {
        let rest = &message[message.rfind(label)? + label.len()..];
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        rest[..end].parse().ok().filter(|&n| n > 0)
    };
    match (number_after("Line: "), number_after("Column: ")) {
        (Some(line), Some(col)) => (line, col),
        _ => (1, 1),
    }
}

/// `sqrust rules --enable/--disable`.
fn set_rule(name: &str, on: bool) {
    let rules = rules();
    let Some(rule) = rules.iter().find(|r| r.name() == name) else {
        eprintln!("sqrust: unknown rule '{}'", name);
        eprintln!("Run `sqrust rules` to see all valid rule names.");
        process::exit(1);
    };
    match config_edit::set_rule(rule.as_ref(), on) {
        Ok(message) => println!("{}", message),
        Err(e) => {
            eprintln!("sqrust: {}", e);
            process::exit(2);
        }
    }
}

fn main() {
    let cli = Cli::parse();

    // Extract the --dialect flag value before branching on the subcommand.
    let cli_dialect: Option<&str> = match &cli.command {
        Commands::Check { dialect, .. } | Commands::Fmt { dialect, .. } => dialect.as_deref(),
        _ => None,
    };

    // Validate the flag early so we fail fast before any file I/O.
    if let Some(d) = cli_dialect {
        if let Err(e) = validate_dialect(d) {
            eprintln!("sqrust: {}", e);
            process::exit(2);
        }
    }

    if let Commands::Check { ref format, .. } = cli.command {
        if let Err(e) = validate_format(format) {
            eprintln!("sqrust: {}", e);
            process::exit(2);
        }
    }

    match cli.command {
        Commands::Check { ref paths, .. } | Commands::Fmt { ref paths, .. } => {
            // Load config from first path arg, or current dir.
            let config_start = paths
                .first()
                .map(PathBuf::as_path)
                .unwrap_or(Path::new("."));
            let config = match Config::load(config_start) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("sqrust: {}", e);
                    process::exit(2);
                }
            };

            // Validate dialect from sqrust.toml (only when no CLI flag overrides it).
            if cli_dialect.is_none() {
                if let Some(d) = config.sqrust.dialect.as_deref() {
                    if let Err(e) = validate_dialect(d) {
                        eprintln!("sqrust: {}", e);
                        process::exit(2);
                    }
                }
            }

            // --dialect flag overrides sqrust.toml dialect.
            let effective_dialect: Option<&str> = cli_dialect.or(config.sqrust.dialect.as_deref());

            let all_rules = rules();
            for warning in config
                .warnings(&all_rules)
                .into_iter()
                .chain(pattern_warnings(&config))
            {
                eprintln!("sqrust: warning: {}", warning);
            }
            let active_rules: Vec<Box<dyn Rule>> = all_rules
                .into_iter()
                .filter(|r| config.is_enabled(r.as_ref()))
                .collect();

            let all_files = collect_sql_files(paths, &config).unwrap_or_else(|e| {
                eprintln!("sqrust: {}", e);
                process::exit(2);
            });
            let files: Vec<PathBuf> = all_files
                .into_iter()
                .filter(|p| {
                    let path = config.path_in_project(p);
                    is_included(&path, &config.sqrust.include)
                        && !is_excluded(&path, &config.sqrust.exclude)
                })
                .collect();

            match cli.command {
                Commands::Check { ref format, .. } => {
                    if files.is_empty() {
                        eprintln!("No SQL files found.");
                        if format == "json" {
                            println!("[]");
                        }
                        process::exit(0);
                    }

                    let use_json = format == "json";
                    let read_failures = std::sync::atomic::AtomicUsize::new(0);

                    let mut violations: Vec<JsonViolation> = files
                        .par_iter()
                        .flat_map(|path| {
                            let source = match std::fs::read_to_string(path) {
                                Ok(s) => s,
                                Err(e) => {
                                    eprintln!("Error reading {}: {}", path.display(), e);
                                    read_failures
                                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                    return Vec::new();
                                }
                            };
                            let ctx = FileContext::from_source_with_dialect(
                                &source,
                                &path.to_string_lossy(),
                                effective_dialect,
                            );
                            let mut diags: Vec<JsonViolation> = ctx
                                .parse_errors
                                .iter()
                                .map(|e| {
                                    let (line, col) = parse_error_position(e);
                                    JsonViolation {
                                        file: path.display().to_string(),
                                        line,
                                        col,
                                        rule: "Parse/Error".to_string(),
                                        message: ctx.restore_tags(e.clone()),
                                        severity: "error",
                                    }
                                })
                                .collect();
                            diags.extend(
                                active_rules
                                    .iter()
                                    .flat_map(|rule| rule.check(&ctx))
                                    .map(|d| JsonViolation {
                                        file: path.display().to_string(),
                                        line: d.line,
                                        col: d.col,
                                        rule: d.rule.to_string(),
                                        message: ctx.restore_tags(d.message),
                                        severity: "warning",
                                    }),
                            );
                            diags
                        })
                        .collect();

                    // Deterministic output regardless of thread scheduling or
                    // directory-entry order: file path, then line, then column.
                    violations.sort_by(|a, b| {
                        a.file
                            .cmp(&b.file)
                            .then(a.line.cmp(&b.line))
                            .then(a.col.cmp(&b.col))
                            .then(a.rule.cmp(&b.rule))
                    });

                    if use_json {
                        let json = serde_json::to_string_pretty(&violations)
                            .unwrap_or_else(|_| "[]".to_string());
                        print_output(&(json + "\n"));
                    } else {
                        let text: String = violations
                            .iter()
                            .map(|v| {
                                format!(
                                    "{}:{}:{}: [{}] {}\n",
                                    v.file, v.line, v.col, v.rule, v.message
                                )
                            })
                            .collect();
                        print_output(&text);
                    }

                    // A file we could not read was never checked, so reporting
                    // success would let a CI gate pass on unchecked SQL.
                    if read_failures.load(std::sync::atomic::Ordering::Relaxed) > 0 {
                        process::exit(1);
                    }

                    if !violations.is_empty() {
                        process::exit(1);
                    }
                }

                Commands::Fmt { check, .. } => {
                    use std::sync::atomic::{AtomicUsize, Ordering};
                    let changed = AtomicUsize::new(0);
                    let failed = AtomicUsize::new(0);

                    files.par_iter().for_each(|path| {
                        let original = match std::fs::read_to_string(path) {
                            Ok(s) => s,
                            Err(e) => {
                                eprintln!("Error reading {}: {}", path.display(), e);
                                failed.fetch_add(1, Ordering::Relaxed);
                                return;
                            }
                        };

                        let name = path.to_string_lossy();
                        let mut current = original.clone();

                        // Parse once up front and re-parse only when a rule
                        // actually rewrites the source. Parsing inside the
                        // rule loop cost one full parse per rule per file.
                        let mut ctx = FileContext::from_source_with_dialect(
                            &current,
                            &name,
                            effective_dialect,
                        );
                        let parsed_before = ctx.parse_errors.is_empty();

                        // One fix can make work for another that ran before it: removing
                        // a comma leaves a trailing space. Repeat until nothing changes.
                        for _ in 0..MAX_FMT_PASSES {
                            let before_pass = current.clone();
                            for rule in &active_rules {
                                if let Some(fixed) = rule.fix(&ctx) {
                                    if fixed != current {
                                        current = fixed;
                                        ctx = FileContext::from_source_with_dialect(
                                            &current,
                                            &name,
                                            effective_dialect,
                                        );
                                    }
                                }
                            }
                            if current == before_pass {
                                break;
                            }
                        }

                        if current == original {
                            return;
                        }

                        // Never write SQL that stopped parsing. Without this a
                        // faulty fix silently replaces valid source with
                        // syntactically broken SQL.
                        if parsed_before && !ctx.parse_errors.is_empty() {
                            eprintln!(
                                "Skipped {}: formatting would produce SQL that no longer parses",
                                path.display()
                            );
                            failed.fetch_add(1, Ordering::Relaxed);
                            return;
                        }

                        // Nor SQL whose values changed. This still parses, so
                        // the check above can't see it, and nothing else would
                        // tell the user.
                        let original_ctx = FileContext::from_source_with_dialect(
                            &original,
                            &name,
                            effective_dialect,
                        );
                        if !original_ctx.has_same_quoted_text(&ctx) {
                            eprintln!(
                                "Skipped {}: formatting would change the text inside a string. \
                                 This is a bug in SQRust; please report it",
                                path.display()
                            );
                            failed.fetch_add(1, Ordering::Relaxed);
                            return;
                        }

                        // The file did not parse to begin with — most often a
                        // dbt model containing Jinja. Only the text-based rules
                        // ran, and the guard above cannot verify the result, so
                        // say so rather than reporting a silent success.
                        if !parsed_before {
                            eprintln!(
                                "Warning: {} could not be parsed; applied text-level fixes only \
                                 (output not syntax-checked)",
                                path.display()
                            );
                        }

                        changed.fetch_add(1, Ordering::Relaxed);

                        if check {
                            println!("Would reformat: {}", path.display());
                            return;
                        }

                        if let Err(e) = std::fs::write(path, &current) {
                            eprintln!("Error writing {}: {}", path.display(), e);
                            failed.fetch_add(1, Ordering::Relaxed);
                        } else {
                            println!("Fixed: {}", path.display());
                        }
                    });

                    // A failed read or write must not report success — CI
                    // gates of the form `sqrust fmt && git diff --exit-code`
                    // would otherwise pass having formatted nothing.
                    if failed.load(Ordering::Relaxed) > 0 {
                        process::exit(1);
                    }
                    if check && changed.load(Ordering::Relaxed) > 0 {
                        process::exit(1);
                    }
                }
                Commands::Rules { .. } => unreachable!(),
            }
        }

        Commands::Rules {
            category,
            enable,
            disable,
        } => {
            if let Some(rule) = enable {
                set_rule(&rule, true);
                return;
            }
            if let Some(rule) = disable {
                set_rule(&rule, false);
                return;
            }

            // List all rules with their enabled/disabled status.
            let config_start = Path::new(".");
            let config = Config::load(config_start).unwrap_or_else(|e| {
                eprintln!("sqrust: {}", e);
                process::exit(2);
            });

            let all_rules = rules();
            let cat_filter = category.as_deref().map(|c| c.to_lowercase());

            let filtered: Vec<_> = all_rules
                .iter()
                .filter(|r| {
                    if let Some(ref cat) = cat_filter {
                        r.name().to_lowercase().starts_with(&format!("{}/", cat))
                            || r.name().to_lowercase() == cat.as_str()
                    } else {
                        true
                    }
                })
                .collect();

            let total = filtered.len();
            let mut enabled_count = 0usize;

            let mut text = String::new();
            for rule in &filtered {
                let on = config.is_enabled(rule.as_ref());
                enabled_count += usize::from(on);
                let (mark, suffix) = match (on, rule.enabled_by_default()) {
                    (true, _) => ("✓", ""),
                    (false, true) => ("✗", "  (disabled)"),
                    (false, false) => ("✗", "  (off by default)"),
                };
                text += &format!("{}  {}{}\n", mark, rule.name(), suffix);
            }

            let disabled_count = total - enabled_count;
            text += &format!(
                "\n{} rules total — {} enabled, {} disabled\n",
                total, enabled_count, disabled_count
            );
            print_output(&text);
        }
    }
}
