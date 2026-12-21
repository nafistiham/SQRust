use crate::Rule;
use serde::Deserialize;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Top-level `sqrust.toml` structure.
///
/// # v0.1.0 — Option A (denylist)
/// All rules are enabled by default. Use `[rules] disable = [...]` to turn
/// specific rules off.
///
/// # Planned — Option B (Ruff-style allowlist, v0.2.0)
/// The fields `select` and `ignore` inside `[rules]` are reserved for a
/// future allowlist model where you opt into rule categories or individual
/// rules rather than opting out. When that lands, existing `disable` configs
/// will continue to work without changes.
#[derive(Deserialize, Default, Debug)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub sqrust: SqrustConfig,
    #[serde(default)]
    pub rules: RulesConfig,
    /// The folder that holds the file, if there is one.
    #[serde(skip)]
    root: Option<PathBuf>,
}

/// `[sqrust]` section — global linter settings.
#[derive(Deserialize, Default, Debug)]
#[serde(deny_unknown_fields)]
pub struct SqrustConfig {
    /// SQL dialect used for parsing all files in the project.
    /// Valid values: "ansi" | "bigquery" | "snowflake" | "duckdb" | "postgres" | "mysql"
    /// The --dialect CLI flag overrides this value.
    pub dialect: Option<String>,

    /// Glob patterns for files to include, relative to the folder of
    /// `sqrust.toml` or any folder in it. Default: all `.sql` files found by
    /// walking the given path.
    #[serde(default)]
    pub include: Vec<String>,

    /// Glob patterns for paths to exclude, relative in the same way.
    /// Example: `["dbt_packages/**", "target/**"]`
    #[serde(default)]
    pub exclude: Vec<String>,
}

/// `[rules]` section — rule selection.
#[derive(Deserialize, Default, Debug)]
#[serde(deny_unknown_fields)]
pub struct RulesConfig {
    /// Rules to disable. All other rules remain active.
    /// Use the full rule name: `"Convention/SelectStar"`.
    ///
    /// # Example
    /// ```toml
    /// [rules]
    /// disable = [
    ///     "Convention/SelectStar",
    ///     "Layout/LongLines",
    /// ]
    /// ```
    #[serde(default)]
    pub disable: Vec<String>,

    /// Rules to turn on that are off by default. `sqrust rules` marks them.
    #[serde(default)]
    pub enable: Vec<String>,
    // ── Option B (reserved, not yet active) ─────────────────────────────────
    // The fields below are planned for v0.2.0. They are commented out so the
    // parser rejects them with a clear error rather than silently ignoring them,
    // giving users an early signal when they try to use them.
    //
    // /// Enable only these rules or categories (allowlist).
    // /// `"Convention"` enables all convention rules.
    // /// `"Convention/SelectStar"` enables one specific rule.
    // pub select: Option<Vec<String>>,
    //
    // /// Disable rules even when they appear in `select` (Ruff-style override).
    // pub ignore: Vec<String>,
}

impl Config {
    /// Load `sqrust.toml` by walking up from `start` to the filesystem root.
    /// Returns `Config::default()` (all rules enabled, no excludes) if no
    /// config file is found.
    pub fn load(start: &Path) -> Result<Self, String> {
        if let Some(path) = find_config(start) {
            let content = fs::read_to_string(&path)
                .map_err(|e| format!("Cannot read {}: {}", path.display(), e))?;
            let config: Config =
                toml::from_str(&content).map_err(|e| format!("Invalid sqrust.toml: {}", e))?;
            Ok(Config {
                root: path.parent().map(Path::to_path_buf),
                ..config
            })
        } else {
            Ok(Config::default())
        }
    }

    /// `path` as the patterns in `[sqrust]` see it: from the folder of
    /// `sqrust.toml` on. The folders above are not part of the project, so
    /// `target/**` must not match a project that is itself in a `target`.
    pub fn path_in_project(&self, path: &Path) -> PathBuf {
        let strip = |path: &Path, root: &Path| path.strip_prefix(root).ok().map(Path::to_path_buf);
        let Some(root) = &self.root else {
            return path.to_path_buf();
        };
        absolute(path)
            .and_then(|path| strip(&path, root))
            // One of them may be written through a link, as `/tmp` is on a Mac.
            .or_else(|| strip(&path.canonicalize().ok()?, &root.canonicalize().ok()?))
            .unwrap_or_else(|| path.to_path_buf())
    }

    /// Returns true if this rule should run.
    pub fn is_enabled(&self, rule: &dyn Rule) -> bool {
        let is_listed = |list: &[String]| list.iter().any(|name| is_name_of(name, rule));
        !is_listed(&self.rules.disable)
            && (rule.enabled_by_default() || is_listed(&self.rules.enable))
    }

    /// Problems with the names in `[rules]`. Each would otherwise be ignored,
    /// and the setting would do nothing.
    pub fn warnings(&self, rules: &[Box<dyn Rule>]) -> Vec<String> {
        let mut warnings = Vec::new();
        for (key, names) in [
            ("disable", &self.rules.disable),
            ("enable", &self.rules.enable),
        ] {
            for name in names {
                match rules.iter().find(|r| is_name_of(name, r.as_ref())) {
                    None => warnings.push(format!(
                        "`{key}` lists '{name}', which is not a rule; run `sqrust rules` to see all names"
                    )),
                    Some(rule) if rule.name() != name => warnings.push(format!(
                        "`{key}` lists '{name}'; write its full name, '{}'",
                        rule.name()
                    )),
                    Some(_) => {}
                }
            }
        }
        warnings
    }
}

/// True if `name` is the rule's name, or its name without the category, which 18
/// rules went by up to version 0.1.4.
pub fn is_name_of(name: &str, rule: &dyn Rule) -> bool {
    rule.name() == name || rule.name().split_once('/').is_some_and(|(_, n)| n == name)
}

/// The full path. `..` is resolved on disk, since walking up from `/a/b/../c`
/// would pass through `/a/b`. Otherwise links stay as they are, so a linked
/// folder belongs to the project it is linked from.
fn absolute(path: &Path) -> Option<PathBuf> {
    let goes_up = path.components().any(|part| part == Component::ParentDir);
    let resolved = if goes_up {
        path.canonicalize().ok()
    } else {
        None
    };
    resolved.or_else(|| {
        Some(
            std::env::current_dir()
                .ok()?
                .join(path)
                .components()
                .collect(),
        )
    })
}

/// Walk up from `start` looking for `sqrust.toml`.
///
/// `start` is made absolute first. A relative path such as `.` or `q.sql`
/// otherwise ends the walk immediately — `Path::new(".").parent()` is `Some("")`
/// and `Path::new("").parent()` is `None` — so a `sqrust.toml` in any parent
/// directory would never be found when the tool is run from a subdirectory.
fn find_config(start: &Path) -> Option<PathBuf> {
    let absolute = absolute(start)?;
    let mut dir = if absolute.is_file() {
        absolute.parent()?.to_path_buf()
    } else {
        absolute
    };

    loop {
        let candidate = dir.join("sqrust.toml");
        if candidate.exists() {
            return Some(candidate);
        }
        match dir.parent() {
            Some(parent) => dir = parent.to_path_buf(),
            None => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Diagnostic, FileContext};

    fn parse(toml: &str) -> Config {
        toml::from_str(toml).expect("valid toml")
    }

    #[test]
    fn empty_config_is_default() {
        let cfg = parse("");
        assert!(cfg.rules.disable.is_empty());
        assert!(cfg.sqrust.exclude.is_empty());
    }

    #[test]
    fn disable_list_parsed() {
        let cfg = parse(
            r#"
[rules]
disable = ["Convention/SelectStar", "Layout/LongLines"]
"#,
        );
        assert_eq!(cfg.rules.disable.len(), 2);
        assert!(cfg
            .rules
            .disable
            .contains(&"Convention/SelectStar".to_string()));
    }

    struct Named(&'static str, bool);

    impl Rule for Named {
        fn name(&self) -> &'static str {
            self.0
        }
        fn check(&self, _: &FileContext) -> Vec<Diagnostic> {
            Vec::new()
        }
        fn enabled_by_default(&self) -> bool {
            self.1
        }
    }

    #[test]
    fn rules_can_be_turned_off_and_on() {
        let on = Named("Layout/On", true);
        let off = Named("Layout/Off", false);
        let cfg = parse("");
        assert!(cfg.is_enabled(&on) && !cfg.is_enabled(&off));
        let cfg = parse("[rules]\ndisable = ['Layout/On']\nenable = ['Layout/Off']");
        assert!(!cfg.is_enabled(&on) && cfg.is_enabled(&off));
        let cfg = parse("[rules]\ndisable = ['Layout/Off']\nenable = ['Layout/Off']");
        assert!(!cfg.is_enabled(&off));
    }

    #[test]
    fn a_name_without_its_category_works_but_warns() {
        let rules: Vec<Box<dyn Rule>> = vec![Box::new(Named("Structure/TooManyJoins", true))];
        let cfg = parse("[rules]\ndisable = ['TooManyJoins', 'Layout/Typo']");
        assert!(!cfg.is_enabled(rules[0].as_ref()));
        let warnings = cfg.warnings(&rules);
        assert_eq!(warnings.len(), 2);
        assert!(warnings[0].contains("'Structure/TooManyJoins'"));
        assert!(warnings[1].contains("'Layout/Typo', which is not a rule"));
    }

    #[test]
    fn exclude_patterns_parsed() {
        let cfg = parse(
            r#"
[sqrust]
exclude = ["dbt_packages/**", "target/**"]
"#,
        );
        assert_eq!(cfg.sqrust.exclude.len(), 2);
    }

    #[test]
    fn dialect_parsed() {
        let cfg = parse(
            r#"
[sqrust]
dialect = "bigquery"
"#,
        );
        assert_eq!(cfg.sqrust.dialect.as_deref(), Some("bigquery"));
    }

    #[test]
    fn unknown_field_rejected() {
        let result: Result<Config, _> = toml::from_str(
            r#"
[rules]
select = ["Convention"]
"#,
        );
        assert!(
            result.is_err(),
            "select is not yet supported and should be rejected"
        );
    }
}
