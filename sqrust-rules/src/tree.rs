//! The queries of a file, each part with its place in the text.
//!
//! Rules used to carry their own copy of this walk. The copies left out parts of
//! a query, such as the arguments of functions, and reported the first match in
//! the file instead of the part they had found.

use sqlparser::ast::{
    BinaryOperator, CastKind, Expr, Function, FunctionArg, FunctionArgExpr, FunctionArgumentClause,
    FunctionArguments, GroupByExpr, Ident, Join, JoinConstraint, JoinOperator, NamedWindowExpr,
    OrderByExpr, Query, Select, SelectItem, SetExpr, Statement, Subscript, TableFactor,
    TableWithJoins, WindowSpec, WindowType,
};
use sqlparser::tokenizer::{Location, Span};
use sqrust_core::{FileContext, Token, TokenKind};
use std::borrow::Cow;
use std::ops::Range;

/// The query of a statement: the statement itself, or the one that fills a
/// view or a table.
fn query_of(statement: &Statement) -> Option<&Query> {
    match statement {
        Statement::Query(query) | Statement::CreateView { query, .. } => Some(query),
        Statement::CreateTable(table) => table.query.as_deref(),
        Statement::Insert(insert) => insert.source.as_deref(),
        _ => None,
    }
}

/// What [`Tree::walk`] comes across, and where it says that is.
pub(crate) enum Node<'a> {
    /// A query with its WITH list, set operations and ORDER BY, at its start.
    Query(&'a Query),
    /// At `SELECT`.
    Select(&'a Select),
    /// An item of a select list, at its first word. Left out for a subquery in
    /// an expression, since nothing refers to the columns of that by name.
    Item(&'a SelectItem),
    /// At `FROM`.
    From(&'a Select),
    /// A join and the SELECT it is part of, at its first keyword.
    Join(&'a Join, &'a Select),
    /// An item of a GROUP BY list, at its first word.
    GroupBy(&'a Expr),
    /// At `HAVING`.
    Having(&'a Select),
    /// An item of the ORDER BY list of a query, at its first word.
    OrderBy(&'a OrderByExpr, &'a Query),
    /// A condition of a CASE, at `WHEN`. With an operand it is a value that the
    /// operand is compared with.
    When {
        operand: Option<&'a Expr>,
        condition: &'a Expr,
    },
    /// At the operator, the function's name, `CASE`, `CAST`, `IN`, `EXISTS` or
    /// `[NOT] BETWEEN`. For anything else, near its start.
    Expr(&'a Expr),
}

/// The queries of a file, with the place of each part in the text.
pub(crate) struct Tree<'a> {
    ctx: &'a FileContext,
    tokens: Cow<'a, [Token]>,
    /// Where each line starts, and whether it is all ASCII.
    lines: Vec<(usize, bool)>,
}

impl<'a> Tree<'a> {
    pub(crate) fn new(ctx: &'a FileContext) -> Self {
        let sql = ctx.sql();
        let tokens = parsed_tokens(ctx);
        let mut start = 0;
        let lines = sql
            .split('\n')
            .map(|line| {
                let entry = (start, line.is_ascii());
                start += line.len() + 1;
                entry
            })
            .collect();
        Tree { ctx, tokens, lines }
    }

    /// Call `visit` with every part of every query and its byte offset, in the
    /// order of the text.
    pub(crate) fn walk(&self, mut visit: impl FnMut(Node<'a>, usize)) {
        let mut walker = Walker {
            tree: self,
            next: 0,
            in_expression: false,
            visit: &mut visit,
        };
        for query in self.ctx.statements.iter().filter_map(query_of) {
            walker.query(query);
        }
    }

    /// The byte offset of a name, or of the token of a SELECT. `None` for the
    /// few names that the parser makes up.
    pub(crate) fn offset(&self, span: Span) -> Option<usize> {
        self.range(span).map(|range| range.start)
    }

    fn range(&self, span: Span) -> Option<Range<usize>> {
        Some(self.offset_of(span.start)?..self.offset_of(span.end)?)
    }

    /// The parser counts lines and characters. This turns that into an offset.
    fn offset_of(&self, place: Location) -> Option<usize> {
        let line = usize::try_from(place.line).ok()?.checked_sub(1)?;
        let column = usize::try_from(place.column).ok()?.checked_sub(1)?;
        let (start, is_ascii) = *self.lines.get(line)?;
        if is_ascii {
            return Some(start + column);
        }
        let rest = &self.ctx.sql()[start..];
        let offset = rest.char_indices().nth(column).map(|(i, _)| i);
        Some(start + offset.unwrap_or(rest.len()))
    }

    /// The index of the first token at or after an offset.
    fn token_from(&self, offset: usize) -> usize {
        self.tokens.partition_point(|token| token.start < offset)
    }

    fn token_at(&self, span: Span) -> Option<usize> {
        self.offset(span).map(|start| self.token_from(start))
    }

    fn start_of(&self, token: usize) -> usize {
        self.tokens
            .get(token)
            .map_or(self.ctx.source.len(), |token| token.start)
    }

    fn depth_of(&self, token: usize) -> usize {
        self.tokens.get(token).map_or(0, |token| token.depth)
    }

    fn is_word(&self, token: usize, word: &str) -> bool {
        let token = self.tokens.get(token);
        token.is_some_and(|token| token.is_word(self.ctx.sql(), word))
    }

    fn closing(&self, open: usize) -> Option<usize> {
        closing_bracket(self.ctx.sql(), &self.tokens, open)
    }

    /// The first token of a query: WITH, SELECT or an opening bracket.
    fn first_token(&self, query: &Query) -> Option<usize> {
        if let Some(with) = &query.with {
            return self.token_at(with.with_token.0.span);
        }
        let mut body = query.body.as_ref();
        loop {
            match body {
                SetExpr::Select(select) => return self.token_at(select.select_token.0.span),
                SetExpr::SetOperation { left, .. } => body = left,
                SetExpr::Query(inner) => return self.first_token(inner)?.checked_sub(1),
                _ => return None,
            }
        }
    }
}

/// The tokens of the file that the parser saw. In a template it only gets the
/// first branch of each `{% if %}`.
fn parsed_tokens(ctx: &FileContext) -> Cow<'_, [Token]> {
    let sql = ctx.sql();
    if sql == ctx.source {
        return Cow::Borrowed(ctx.tokens());
    }
    let is_left_out = |token: &Token| sql.as_bytes()[token.start].is_ascii_whitespace();
    let mut depth = 0usize;
    let kept = ctx
        .tokens()
        .iter()
        .filter(|token| !is_left_out(token))
        .map(|token| {
            let is_one_of = |brackets: &str| {
                token.kind == TokenKind::Symbol && brackets.contains(token.text(&ctx.source))
            };
            if is_one_of(")]}") {
                depth = depth.saturating_sub(1);
            }
            let token_depth = depth;
            if is_one_of("([{") {
                depth += 1;
            }
            Token {
                depth: token_depth,
                ..*token
            }
        });
    Cow::Owned(kept.collect())
}

/// Goes through the tree and the tokens side by side.
///
/// The parser says where names and SELECTs are, but not where operators and
/// other keywords are. Since the walk follows the text, those are the next ones
/// after the last thing visited.
struct Walker<'t, 'a> {
    tree: &'t Tree<'a>,
    /// The token after the last one that was recognised.
    next: usize,
    in_expression: bool,
    visit: &'t mut dyn FnMut(Node<'a>, usize),
}

impl<'a> Walker<'_, 'a> {
    fn emit(&mut self, node: Node<'a>, token: usize) {
        (self.visit)(node, self.tree.start_of(token));
    }

    /// Move past the next of `texts`, which are keywords or operators, and
    /// return its token. With a depth, only look in the current brackets.
    /// Without a match in the statement, stay here.
    fn seek(&mut self, texts: &[&str], depth: Option<usize>) -> usize {
        let sql = self.tree.ctx.sql();
        for (i, token) in self.tree.tokens.iter().enumerate().skip(self.next) {
            if token.is_symbol(sql, ';') || depth.is_some_and(|depth| token.depth < depth) {
                break;
            }
            if depth.is_some_and(|depth| token.depth > depth) {
                continue;
            }
            let found = texts.iter().find(|text| match token.kind {
                TokenKind::Word => token.is_word(sql, text),
                TokenKind::Symbol => sql[token.start..].starts_with(**text),
                _ => false,
            });
            if let Some(text) = found {
                self.next = i + 1;
                while self.tree.start_of(self.next) < token.start + text.len() {
                    self.next += 1;
                }
                return i;
            }
        }
        self.next
    }

    /// Move past a name, whose place the parser knows.
    fn pass(&mut self, name: Option<&Ident>) {
        if let Some(range) = name.and_then(|name| self.tree.range(name.span)) {
            self.next = self.tree.token_from(range.end);
        }
    }

    fn query(&mut self, query: &'a Query) {
        let first = self.tree.first_token(query).unwrap_or(self.next);
        let depth = self.tree.depth_of(first);
        self.emit(Node::Query(query), first);
        for cte in query.with.iter().flat_map(|with| &with.cte_tables) {
            self.subquery(&cte.query, false);
        }
        self.body(&query.body);
        if let Some(order_by) = &query.order_by {
            self.seek(&["ORDER"], Some(depth));
            self.seek(&["BY"], Some(depth));
            self.list(&order_by.exprs, depth, |walker, item, token| {
                walker.emit(Node::OrderBy(item, query), token);
                walker.expr(&item.expr);
            });
        }
    }

    fn subquery(&mut self, query: &'a Query, in_expression: bool) {
        let outer = std::mem::replace(&mut self.in_expression, in_expression);
        self.query(query);
        self.in_expression = outer;
    }

    fn body(&mut self, body: &'a SetExpr) {
        // A UNION nests to the left, and generated SQL can have thousands.
        let mut others = Vec::new();
        let mut first = body;
        while let SetExpr::SetOperation { left, right, .. } = first {
            others.push(right);
            first = left;
        }
        match first {
            SetExpr::Select(select) => self.select(select),
            SetExpr::Query(query) => self.query(query),
            SetExpr::Insert(statement) => {
                query_of(statement).into_iter().for_each(|q| self.query(q))
            }
            _ => {}
        }
        for other in others.into_iter().rev() {
            self.body(other);
        }
    }

    fn select(&mut self, select: &'a Select) {
        let keyword = self.tree.token_at(select.select_token.0.span);
        let keyword = keyword.unwrap_or(self.next);
        let depth = self.tree.depth_of(keyword);
        self.emit(Node::Select(select), keyword);
        self.next = self.first_item(select, keyword + 1);
        self.list(&select.projection, depth, |walker, item, token| {
            if !walker.in_expression {
                walker.emit(Node::Item(item), token);
            }
            if let SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } = item {
                walker.expr(expr);
            }
        });
        if !select.from.is_empty() {
            let from = self.seek(&["FROM"], Some(depth));
            self.emit(Node::From(select), from);
            self.list(&select.from, depth, |walker, tables, _| {
                walker.tables(tables, select, depth);
            });
        }
        for view in &select.lateral_views {
            self.expr(&view.lateral_view);
        }
        for condition in select.prewhere.iter().chain(&select.selection) {
            self.seek(&["PREWHERE", "WHERE"], Some(depth));
            self.expr(condition);
        }
        match &select.group_by {
            GroupByExpr::Expressions(items, _) if !items.is_empty() => {
                self.seek(&["GROUP"], Some(depth));
                self.seek(&["BY"], Some(depth));
                self.list(items, depth, |walker, item, token| {
                    walker.emit(Node::GroupBy(item), token);
                    walker.expr(item);
                });
            }
            _ => {}
        }
        if let Some(having) = &select.having {
            let keyword = self.seek(&["HAVING"], Some(depth));
            self.emit(Node::Having(select), keyword);
            self.expr(having);
        }
        for window in &select.named_window {
            if let NamedWindowExpr::WindowSpec(spec) = &window.1 {
                each_in_window(spec, &mut |expr| self.expr(expr));
            }
        }
        if let Some(qualify) = &select.qualify {
            self.seek(&["QUALIFY"], Some(depth));
            self.expr(qualify);
        }
    }

    /// Skip what can be between SELECT and its first item.
    fn first_item(&self, select: &Select, mut token: usize) -> usize {
        let has_top = select.top.is_some();
        loop {
            let is_one_of = |words: &[&str]| words.iter().any(|w| self.tree.is_word(token, w));
            token += if is_one_of(&["DISTINCT", "ALL"]) || (has_top && is_one_of(&["PERCENT"])) {
                1
            } else if is_one_of(&["AS"]) || (has_top && is_one_of(&["WITH"])) {
                2 // AS STRUCT, WITH TIES
            } else if is_one_of(&["ON"]) || (has_top && is_one_of(&["TOP"])) {
                let end = self.tree.closing(token + 1).unwrap_or(token + 1);
                end + 1 - token
            } else {
                return token;
            };
        }
    }

    /// Visit the items of a list. The first one is next, and each of the others
    /// follows a comma.
    fn list<T>(
        &mut self,
        items: &'a [T],
        depth: usize,
        mut visit: impl FnMut(&mut Self, &'a T, usize),
    ) {
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.seek(&[","], Some(depth));
            }
            let first = self.next;
            visit(self, item, first);
        }
    }

    fn tables(&mut self, tables: &'a TableWithJoins, select: &'a Select, depth: usize) {
        self.relation(&tables.relation, select, depth);
        for join in &tables.joins {
            let keyword = self.seek(JOIN_WORDS, Some(depth));
            self.emit(Node::Join(join, select), keyword);
            if !self.tree.is_word(keyword, "JOIN") {
                self.seek(&["JOIN", "APPLY"], Some(depth));
            }
            self.relation(&join.relation, select, depth);
            if let Some(condition) = join_condition(join) {
                self.expr(condition);
            }
        }
    }

    fn relation(&mut self, relation: &'a TableFactor, select: &'a Select, depth: usize) {
        match relation {
            TableFactor::Table { name, args, .. } => {
                self.pass(name.0.last());
                let args = args.iter().flat_map(|args| &args.args);
                args.filter_map(argument).for_each(|arg| self.expr(arg));
            }
            TableFactor::Function { name, args, .. } => {
                self.pass(name.0.last());
                args.iter()
                    .filter_map(argument)
                    .for_each(|arg| self.expr(arg));
            }
            TableFactor::Derived { subquery, .. } => self.subquery(subquery, false),
            TableFactor::TableFunction { expr, .. }
            | TableFactor::JsonTable {
                json_expr: expr, ..
            }
            | TableFactor::OpenJsonTable {
                json_expr: expr, ..
            } => self.expr(expr),
            TableFactor::UNNEST { array_exprs, .. } => {
                array_exprs.iter().for_each(|e| self.expr(e))
            }
            TableFactor::NestedJoin {
                table_with_joins, ..
            } => self.tables(table_with_joins, select, depth + 1),
            TableFactor::Pivot { table, .. }
            | TableFactor::Unpivot { table, .. }
            | TableFactor::MatchRecognize { table, .. } => self.relation(table, select, depth),
        }
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::BinaryOp { .. } => self.operators(expr),
            Expr::Function(function) => self.function(expr, function),
            Expr::Case { .. } => self.case(expr),
            Expr::Identifier(name) => self.names(expr, std::slice::from_ref(name)),
            Expr::CompoundIdentifier(names) => self.names(expr, names),
            Expr::Between {
                expr: operand,
                negated,
                low,
                high,
            } => {
                self.expr(operand);
                self.keyword(expr, if *negated { "NOT" } else { "BETWEEN" });
                self.expr(low);
                self.seek(&["AND"], None);
                self.expr(high);
            }
            Expr::InSubquery {
                expr: operand,
                subquery,
                ..
            } => {
                self.expr(operand);
                self.keyword(expr, "IN");
                self.subquery(subquery, true);
            }
            Expr::Exists { subquery, .. } => {
                self.keyword(expr, "EXISTS");
                self.subquery(subquery, true);
            }
            Expr::Subquery(subquery) => {
                self.emit(Node::Expr(expr), self.next);
                self.subquery(subquery, true);
            }
            Expr::IsDistinctFrom(left, right) | Expr::IsNotDistinctFrom(left, right) => {
                self.expr(left);
                self.keyword(expr, "FROM");
                self.expr(right);
            }
            Expr::Cast {
                kind: CastKind::DoubleColon,
                expr: operand,
                ..
            } => {
                self.expr(operand);
                self.keyword(expr, "::");
            }
            Expr::Cast { expr: operand, .. } => {
                let keyword = self.seek(&["CAST", "TRY_CAST", "SAFE_CAST"], None);
                self.emit(Node::Expr(expr), keyword);
                self.brackets(|walker| walker.expr(operand));
            }
            _ => {
                self.emit(Node::Expr(expr), self.next);
                each_child(expr, &mut |child| self.expr(child));
            }
        }
    }

    fn names(&mut self, expr: &'a Expr, names: &[Ident]) {
        let first = names.first().and_then(|name| self.tree.token_at(name.span));
        self.emit(Node::Expr(expr), first.unwrap_or(self.next));
        self.pass(names.last());
    }

    fn keyword(&mut self, expr: &'a Expr, keyword: &str) {
        let token = self.seek(&[keyword], None);
        self.emit(Node::Expr(expr), token);
    }

    /// Visit what is in the brackets that open next, and go on after them.
    fn brackets(&mut self, visit: impl FnOnce(&mut Self)) {
        let closing = self.tree.closing(self.next);
        visit(self);
        self.next = closing.map_or(self.next, |closing| closing + 1);
    }

    fn operators(&mut self, expr: &'a Expr) {
        // `a OR b OR c` nests to the left, and generated SQL can have thousands.
        let mut operations = Vec::new();
        let mut first = expr;
        while let Expr::BinaryOp { left, .. } = first {
            operations.push(first);
            first = left;
        }
        self.expr(first);
        for operation in operations.into_iter().rev() {
            let Expr::BinaryOp { op, right, .. } = operation else {
                continue;
            };
            let token = match op {
                BinaryOperator::NotEq => self.seek(&["<>", "!="], None),
                _ => self.seek(&[&op.to_string()], None),
            };
            self.emit(Node::Expr(operation), token);
            self.expr(right);
        }
    }

    fn function(&mut self, expr: &'a Expr, function: &'a Function) {
        self.names(expr, &function.name.0);
        self.brackets(|walker| {
            if let FunctionArguments::Subquery(subquery) = &function.args {
                walker.subquery(subquery, true);
            }
            each_argument(function, &mut |argument| walker.expr(argument));
        });
        each_filter(function, &mut |child| self.expr(child));
        if let Some(WindowType::WindowSpec(spec)) = &function.over {
            self.seek(&["OVER"], None);
            self.brackets(|walker| each_in_window(spec, &mut |child| walker.expr(child)));
        }
    }

    fn case(&mut self, expr: &'a Expr) {
        let Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } = expr
        else {
            return;
        };
        let operand = operand.as_deref();
        self.keyword(expr, "CASE");
        operand.into_iter().for_each(|operand| self.expr(operand));
        for (condition, result) in conditions.iter().zip(results) {
            let when = self.seek(&["WHEN"], None);
            self.emit(Node::When { operand, condition }, when);
            self.expr(condition);
            self.expr(result);
        }
        else_result.iter().for_each(|result| self.expr(result));
        self.seek(&["END"], None);
    }
}

/// The words that a join can start with.
const JOIN_WORDS: &[&str] = &[
    "JOIN", "INNER", "LEFT", "RIGHT", "FULL", "CROSS", "NATURAL", "OUTER", "SEMI", "ANTI", "ASOF",
    "GLOBAL",
];

/// Call `visit` with each direct part of an expression, in the order of the
/// text. Subqueries are left out, and so are a few rare kinds of expression.
pub(crate) fn each_child<'a>(expr: &'a Expr, visit: &mut dyn FnMut(&'a Expr)) {
    match expr {
        Expr::JsonAccess { value: e, .. }
        | Expr::CompositeAccess { expr: e, .. }
        | Expr::IsFalse(e)
        | Expr::IsNotFalse(e)
        | Expr::IsTrue(e)
        | Expr::IsNotTrue(e)
        | Expr::IsNull(e)
        | Expr::IsNotNull(e)
        | Expr::IsUnknown(e)
        | Expr::IsNotUnknown(e)
        | Expr::InSubquery { expr: e, .. }
        | Expr::UnaryOp { expr: e, .. }
        | Expr::Cast { expr: e, .. }
        | Expr::Extract { expr: e, .. }
        | Expr::Ceil { expr: e, .. }
        | Expr::Floor { expr: e, .. }
        | Expr::Collate { expr: e, .. }
        | Expr::Nested(e)
        | Expr::Named { expr: e, .. }
        | Expr::OuterJoin(e)
        | Expr::Prior(e) => visit(e),
        Expr::IsDistinctFrom(left, right)
        | Expr::IsNotDistinctFrom(left, right)
        | Expr::BinaryOp { left, right, .. }
        | Expr::AnyOp { left, right, .. }
        | Expr::AllOp { left, right, .. } => {
            visit(left);
            visit(right);
        }
        Expr::Like { expr, pattern, .. }
        | Expr::ILike { expr, pattern, .. }
        | Expr::SimilarTo { expr, pattern, .. }
        | Expr::RLike { expr, pattern, .. } => {
            visit(expr);
            visit(pattern);
        }
        Expr::InUnnest {
            expr, array_expr, ..
        } => {
            visit(expr);
            visit(array_expr);
        }
        Expr::AtTimeZone {
            timestamp,
            time_zone,
        } => {
            visit(timestamp);
            visit(time_zone);
        }
        Expr::Position { expr, r#in } => {
            visit(expr);
            visit(r#in);
        }
        Expr::Between {
            expr, low, high, ..
        } => {
            visit(expr);
            visit(low);
            visit(high);
        }
        Expr::InList { expr, list, .. } => {
            visit(expr);
            list.iter().for_each(visit);
        }
        Expr::Convert { expr, styles, .. } => {
            visit(expr);
            styles.iter().for_each(visit);
        }
        Expr::Substring {
            expr,
            substring_from,
            substring_for,
            ..
        } => {
            visit(expr);
            substring_from
                .iter()
                .chain(substring_for)
                .for_each(|e| visit(e));
        }
        Expr::Trim {
            expr,
            trim_what,
            trim_characters,
            ..
        } => {
            trim_what.iter().for_each(|e| visit(e));
            visit(expr);
            trim_characters.iter().flatten().for_each(visit);
        }
        Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => {
            operand.iter().for_each(|e| visit(e));
            for (condition, result) in conditions.iter().zip(results) {
                visit(condition);
                visit(result);
            }
            else_result.iter().for_each(|e| visit(e));
        }
        Expr::Function(function) => each_in_function(function, visit),
        Expr::GroupingSets(sets) | Expr::Cube(sets) | Expr::Rollup(sets) => {
            sets.iter().flatten().for_each(visit);
        }
        Expr::Tuple(items) | Expr::Struct { values: items, .. } => items.iter().for_each(visit),
        Expr::Array(array) => array.elem.iter().for_each(visit),
        Expr::Subscript { expr, subscript } => {
            visit(expr);
            if let Subscript::Index { index } = subscript.as_ref() {
                visit(index);
            }
        }
        Expr::Interval(interval) => visit(&interval.value),
        Expr::Lambda(lambda) => visit(&lambda.body),
        _ => {}
    }
}

fn each_in_function<'a>(function: &'a Function, visit: &mut dyn FnMut(&'a Expr)) {
    each_argument(function, visit);
    each_filter(function, visit);
    if let Some(WindowType::WindowSpec(spec)) = &function.over {
        each_in_window(spec, visit);
    }
}

fn each_argument<'a>(function: &'a Function, visit: &mut dyn FnMut(&'a Expr)) {
    arguments(function).for_each(&mut *visit);
    if let FunctionArguments::List(list) = &function.args {
        for clause in &list.clauses {
            if let FunctionArgumentClause::OrderBy(items) = clause {
                items.iter().for_each(|item| visit(&item.expr));
            }
        }
    }
}

/// What is between the arguments of a function and its OVER.
fn each_filter<'a>(function: &'a Function, visit: &mut dyn FnMut(&'a Expr)) {
    function
        .within_group
        .iter()
        .for_each(|item| visit(&item.expr));
    function.filter.iter().for_each(|e| visit(e));
}

fn each_in_window<'a>(spec: &'a WindowSpec, visit: &mut dyn FnMut(&'a Expr)) {
    spec.partition_by.iter().for_each(&mut *visit);
    spec.order_by.iter().for_each(|item| visit(&item.expr));
}

fn argument(argument: &FunctionArg) -> Option<&Expr> {
    match argument {
        FunctionArg::Named { arg, .. }
        | FunctionArg::ExprNamed { arg, .. }
        | FunctionArg::Unnamed(arg) => match arg {
            FunctionArgExpr::Expr(expr) => Some(expr),
            _ => None,
        },
    }
}

/// The arguments of a function that are expressions, so not the `*` of
/// `COUNT(*)`.
pub(crate) fn arguments(function: &Function) -> impl Iterator<Item = &Expr> {
    let list = match &function.args {
        FunctionArguments::List(list) => list.args.as_slice(),
        _ => &[],
    };
    list.iter().filter_map(argument)
}

/// The ON condition of a join.
pub(crate) fn join_condition(join: &Join) -> Option<&Expr> {
    match join_constraint(join)? {
        JoinConstraint::On(condition) => Some(condition),
        _ => None,
    }
}

/// How a join matches rows. `None` for kinds that never have a condition.
pub(crate) fn join_constraint(join: &Join) -> Option<&JoinConstraint> {
    match &join.join_operator {
        JoinOperator::Inner(constraint)
        | JoinOperator::LeftOuter(constraint)
        | JoinOperator::RightOuter(constraint)
        | JoinOperator::FullOuter(constraint)
        | JoinOperator::Semi(constraint)
        | JoinOperator::LeftSemi(constraint)
        | JoinOperator::RightSemi(constraint)
        | JoinOperator::Anti(constraint)
        | JoinOperator::LeftAnti(constraint)
        | JoinOperator::RightAnti(constraint)
        | JoinOperator::AsOf { constraint, .. } => Some(constraint),
        JoinOperator::CrossJoin | JoinOperator::CrossApply | JoinOperator::OuterApply => None,
    }
}

/// The bracket that closes the one at token `open`, if that is one.
pub(crate) fn closing_bracket(sql: &str, tokens: &[Token], open: usize) -> Option<usize> {
    let bracket = tokens.get(open)?;
    if !bracket.is_symbol(sql, '(') {
        return None;
    }
    (open + 1..tokens.len()).find(|&i| tokens[i].depth <= bracket.depth)
}
