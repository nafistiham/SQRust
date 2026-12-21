use super::start_of;
use sqrust_core::{Diagnostic, FileContext, Rule};
use sqlparser::ast::Statement;

pub struct TooManyCtes {
    /// Maximum number of CTEs allowed per query. Queries with more CTEs than
    /// this are flagged.
    pub max_ctes: usize,
}

impl Default for TooManyCtes {
    fn default() -> Self {
        TooManyCtes { max_ctes: 5 }
    }
}

impl Rule for TooManyCtes {
    fn name(&self) -> &'static str {
        "Structure/TooManyCtes"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();

        for stmt in &ctx.statements {
            if let Statement::Query(query) = stmt {
                if let Some(with) = &query.with {
                    let n = with.cte_tables.len();
                    if n > self.max_ctes {
                        let first_extra = &with.cte_tables[self.max_ctes].alias.name;
                        let (line, col) = start_of(first_extra.span).unwrap_or((1, 1));
                        diags.push(Diagnostic {
                            rule: self.name(),
                            message: format!(
                                "Query defines {n} CTEs, exceeding the maximum of {max}",
                                n = n,
                                max = self.max_ctes,
                            ),
                            line,
                            col,
                        });
                    }
                }
            }
        }

        diags
    }
}
