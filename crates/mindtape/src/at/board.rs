//! The board holds one row per project and one cell per `[[board.columns]]` entry.
//!
//! A column is a `filter`, whose cell counts the project's matching tasks, or
//! a `top`, whose cell is the first matching task in the project's default
//! order. Each is a Typst expression under the project's own config, so `@view`
//! reads the project's view, and `fallback` stands in when the project lacks
//! one. `hide` is a Typst expression over the cells. A column name Typst reads
//! as an identifier binds to its count as a number or its top task's title.
//! An empty top binds as `""`. A failed cell the expression reads leaves the
//! row visible. `sort` reads the cells by column name.
//!
//! The built-in columns are `board.toml`. `[board]` overrides them key by key,
//! and `[at.<name>.board]` for one set. A `columns` layer drops `sort` and `hide`.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;

use serde::Deserialize;
use typst::foundations::Value;

use crate::collect::hide_identifiers;
use crate::config::Config;
use crate::expr::Compiled;
use crate::filter::{Filter, FilterError};
use crate::graph::ready::Readiness;
use crate::model::Task;
use crate::sort::default_order_with;

/// The built-in board, the bottom layer under `[board]`.
const SHIPPED: &str = include_str!("board.toml");

/// One board layer as written. Each key overrides the layer below it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoardSpec {
    /// The columns, in display order.
    pub columns: Option<Vec<BoardColumn>>,
    /// Row order: `column`, `column:asc` or `column:desc`, ties broken by
    /// the next entry and then by set order.
    pub sort: Option<Vec<String>>,
    /// A Typst expression over the cells. Each column name Typst reads as an
    /// identifier binds to its count as a number or its top task's title, and
    /// an empty top binds as `""`. The board hides a row the expression holds
    /// for. A failed cell the expression reads leaves the row visible. An
    /// empty expression leaves every row visible.
    pub hide: Option<String>,
}

/// One `[[board.columns]]` entry. It sets exactly one of `filter` and `top`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoardColumn {
    /// The column's name, which `sort` and `hide` read it by.
    pub name: String,
    /// A filter whose matching tasks the cell counts.
    pub filter: Option<String>,
    /// A filter whose first task, in the project's default order, is the cell.
    pub top: Option<String>,
    /// The filter to use instead when the project lacks a view the column's
    /// filter names.
    pub fallback: Option<String>,
}

impl BoardColumn {
    /// The column's own filter, `filter` or `top`.
    fn expr(&self) -> &str {
        self.filter.as_deref().or(self.top.as_deref()).unwrap_or("")
    }
}

/// Holds one column's parsed filter and its fallback. The shared filter query
/// compiles both against each project's config.
#[derive(Debug, Clone)]
struct ColumnQuery {
    main: Filter,
    fallback: Option<Filter>,
}

impl ColumnQuery {
    /// Parse `column`'s filter and fallback at board load.
    fn parse(column: &BoardColumn) -> Result<Self, String> {
        let name = &column.name;
        let main = parse_column_filter(name, column.expr())?;
        let fallback = column
            .fallback
            .as_deref()
            .map(|expr| parse_column_filter(name, expr))
            .transpose()?;
        Ok(Self { main, fallback })
    }

    /// Returns the filter this row runs. It is the fallback when the column
    /// references a view the project's config lacks, and the column's own
    /// filter otherwise.
    fn active(&self, config: &Config) -> &Filter {
        match &self.fallback {
            Some(fallback)
                if self
                    .main
                    .view_refs()
                    .iter()
                    .any(|view| !config.views.contains_key(view)) =>
            {
                fallback
            }
            _ => &self.main,
        }
    }
}

/// Parses one column's filter, prefixing a parse error with the column key.
fn parse_column_filter(name: &str, expr: &str) -> Result<Filter, String> {
    Filter::parse(expr).map_err(|err| format!("column '{name}': {err}"))
}

/// Holds the compiled `hide` expression over the cells. The Typst function
/// takes one parameter per column whose name is a plain Typst identifier.
struct HideQuery {
    /// Each bound column's cell index and name, in parameter order.
    columns: Vec<(usize, String)>,
    /// Every free identifier the expression reads, so a read of a failed cell
    /// is an error.
    reads: BTreeSet<String>,
    query: RefCell<Compiled>,
}

impl std::fmt::Debug for HideQuery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("HideQuery").field(&self.columns).finish()
    }
}

impl HideQuery {
    /// Compiles `source` as a function of `columns`. A column whose name Typst
    /// cannot read as an identifier stays unbound, and reading it fails
    /// compilation.
    fn parse(source: &str, columns: &[BoardColumn]) -> Result<Self, String> {
        let reads = hide_identifiers(source).map_err(|err| format!("hide: {err}"))?;
        let mut bound = Vec::new();
        let mut params = Vec::new();
        for (index, column) in columns.iter().enumerate() {
            if hide_binds(&column.name) {
                bound.push((index, column.name.clone()));
                params.push(column.name.as_str());
            }
        }
        let query = Compiled::new(source, &params).map_err(|err| format!("hide: {err}"))?;
        Ok(Self {
            columns: bound,
            reads,
            query: RefCell::new(query),
        })
    }

    /// Calls the expression over `cells`. A failed or missing cell the
    /// expression reads is an error. The row then stays visible.
    fn call(&self, cells: &[Cell]) -> Result<Value, String> {
        let mut args = Vec::with_capacity(self.columns.len());
        for (index, name) in &self.columns {
            let cell = cells.get(*index);
            if self.reads.contains(name) {
                match cell {
                    Some(Cell::Failed(message)) => return Err(message.clone()),
                    None => return Err(format!("the row has no cell '{name}'")),
                    _ => {}
                }
            }
            args.push(cell.map_or(Value::None, hidden_value));
        }
        self.query
            .borrow_mut()
            .call(&args)
            .map_err(|err| err.to_string())
    }

    /// Answers whether the expression holds for `cells`.
    fn eval(&self, cells: &[Cell]) -> Result<bool, String> {
        match self.call(cells)? {
            Value::Bool(flag) => Ok(flag),
            other => Err(format!("must answer a bool, not {}", other.ty())),
        }
    }

    /// Probes representative cells (counts of `1`, top titles of `task title`)
    /// and rejects runtime or non-bool errors. An empty probe catches unknown names a branch hides.
    fn probe(&self, cells: &[Cell]) -> Result<(), String> {
        self.eval(cells).map(|_| ())?;
        let empty = cells.iter().map(|cell| match cell {
            Cell::Top(_) => Cell::Top(None),
            _ => Cell::Count(0),
        });
        match self.call(&empty.collect::<Vec<_>>()) {
            Err(err) if err.starts_with("unknown variable: ") => Err(err),
            _ => Ok(()),
        }
    }
}

/// The value `hide` reads for one cell: a count as a number, a top cell as its
/// task's title, and an empty top as empty text.
fn hidden_value(cell: &Cell) -> Value {
    match cell {
        Cell::Count(count) => Value::Float(count_f64(*count)),
        Cell::Top(top) => {
            let title = top.as_ref().map_or("", |top| top.title.as_str());
            Value::Str(title.into())
        }
        Cell::Failed(_) => Value::None,
    }
}

/// Whether Typst reads `name` as one plain identifier a parameter can bind. A
/// pattern, assignment, literal or keyword stays unbound.
fn hide_binds(name: &str) -> bool {
    let root = typst_syntax::parse_code(&format!("let {name} = none"));
    let (errors, _warnings) = root.errors_and_warnings();
    if !errors.is_empty() {
        return false;
    }
    let mut idents = Vec::new();
    collect_idents(&root, &mut idents);
    matches!(idents.as_slice(), [only] if only == name)
}

/// Collect every identifier leaf under `node`.
fn collect_idents(node: &typst_syntax::SyntaxNode, out: &mut Vec<String>) {
    if node.kind() == typst_syntax::SyntaxKind::Ident {
        out.push(node.leaf_text().as_str().to_owned());
    }
    for child in node.children() {
        collect_idents(child, out);
    }
}

/// A resolved, checked board.
#[derive(Debug, Clone)]
pub struct Board {
    columns: Vec<BoardColumn>,
    /// Each column's parsed filter and fallback, in column order.
    queries: Vec<ColumnQuery>,
    sort: Vec<String>,
    hide: Option<String>,
    /// The compiled `hide` expression, when the board has one.
    hide_query: Option<Rc<HideQuery>>,
}

impl PartialEq for Board {
    fn eq(&self, other: &Self) -> bool {
        self.columns == other.columns && self.sort == other.sort && self.hide == other.hide
    }
}

impl Eq for Board {}

/// One cell of a project's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    /// A `filter` column: how many tasks matched.
    Count(usize),
    /// A `top` column: the first matching task, if any matched.
    Top(Option<TopTask>),
    /// The column's filter failed. The message references the column.
    Failed(String),
}

/// The task a `top` cell shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopTask {
    /// Its stem.
    pub id: String,
    /// Its title.
    pub title: String,
    /// Its file, as the project loaded it.
    pub file: PathBuf,
}

impl Board {
    /// Layer `specs` from the bottom up over the built-in board, then check it.
    ///
    /// # Errors
    /// A message that references the first malformed column, sort spec or `hide`.
    pub(crate) fn resolve(specs: &[Option<&BoardSpec>]) -> Result<Self, String> {
        let shipped: BoardSpec = toml::from_str(SHIPPED).map_err(|err| err.to_string())?;
        let mut columns = shipped.columns.unwrap_or_default();
        let mut sort = shipped.sort.unwrap_or_default();
        let mut hide = shipped.hide;
        for spec in specs.iter().flatten() {
            // New columns drop the sort and hide below, which read the old ones.
            if let Some(new_columns) = &spec.columns {
                columns.clone_from(new_columns);
                sort.clear();
                hide = None;
            }
            if let Some(new_sort) = &spec.sort {
                sort.clone_from(new_sort);
            }
            if let Some(new_hide) = &spec.hide {
                hide = Some(new_hide.clone()).filter(|hide| !hide.trim().is_empty());
            }
        }
        let queries = check_columns(&columns)?;
        for spec in &sort {
            sort_key(&columns, spec)?;
        }
        let hide_query = hide
            .as_deref()
            .map(|source| HideQuery::parse(source, &columns))
            .transpose()?
            .map(Rc::new);
        let board = Self {
            columns,
            queries,
            sort,
            hide,
            hide_query,
        };
        let dry: Vec<Cell> = board
            .columns
            .iter()
            .map(|column| match column.top {
                Some(_) => Cell::Top(Some(TopTask {
                    id: "probe".to_owned(),
                    title: "task title".to_owned(),
                    file: "probe.typ".into(),
                })),
                None => Cell::Count(1),
            })
            .collect();
        if let Some(hide) = &board.hide_query {
            hide.probe(&dry).map_err(|err| format!("hide: {err}"))?;
        }
        Ok(board)
    }

    /// The columns, in display order.
    #[must_use]
    pub fn columns(&self) -> &[BoardColumn] {
        &self.columns
    }

    /// The row order, as written.
    #[must_use]
    pub fn sort(&self) -> &[String] {
        &self.sort
    }

    /// The `hide` expression, or `None` when no row hides.
    #[must_use]
    pub fn hide(&self) -> Option<&str> {
        self.hide.as_deref()
    }

    /// One project's cells, one per column, under its own `config`.
    #[must_use]
    pub fn row(&self, tasks: &[Task], config: &Config) -> Vec<Cell> {
        let readiness = Readiness::compute(tasks, config);
        self.columns
            .iter()
            .zip(&self.queries)
            .map(|(column, query)| {
                cell(column, query, tasks, config, &readiness)
                    .unwrap_or_else(|err| Cell::Failed(format!("column '{}': {err}", column.name)))
            })
            .collect()
    }

    /// Whether `hide` hides a row with these cells. A row whose `hide` reads a
    /// failed cell stays. Its failure then shows.
    #[must_use]
    pub fn hides(&self, cells: &[Cell]) -> bool {
        self.eval_hide(cells).unwrap_or(false)
    }

    /// Sort `rows` by `sort`, reading each row's cells through `cells`. A
    /// failed or missing cell sorts last either way. Ties keep their order.
    pub fn sort_rows<T>(&self, rows: &mut [T], cells: impl Fn(&T) -> &[Cell]) {
        let keys: Vec<(usize, bool)> = self
            .sort
            .iter()
            .filter_map(|spec| sort_key(&self.columns, spec).ok())
            .collect();
        rows.sort_by(|left, right| {
            let (left, right) = (cells(left), cells(right));
            keys.iter()
                .fold(Ordering::Equal, |order, &(index, descending)| {
                    order.then_with(|| compare_cells(left.get(index), right.get(index), descending))
                })
        });
    }

    fn eval_hide(&self, cells: &[Cell]) -> Result<bool, String> {
        let Some(hide) = &self.hide_query else {
            return Ok(false);
        };
        hide.eval(cells).map_err(|err| format!("hide: {err}"))
    }
}

/// Validate the columns and parse each one's filter expressions.
fn check_columns(columns: &[BoardColumn]) -> Result<Vec<ColumnQuery>, String> {
    let mut seen = BTreeSet::new();
    let mut queries = Vec::with_capacity(columns.len());
    for column in columns {
        let name = &column.name;
        if name.is_empty() {
            return Err("a column needs a `name`".to_owned());
        }
        if !seen.insert(name.as_str()) {
            return Err(format!("column '{name}' appears twice"));
        }
        if column.filter.is_some() == column.top.is_some() {
            return Err(format!("column '{name}' needs one of `filter` and `top`"));
        }
        queries.push(ColumnQuery::parse(column)?);
    }
    Ok(queries)
}

/// `spec`'s column index and whether it sorts descending, over `columns`.
fn sort_key(columns: &[BoardColumn], spec: &str) -> Result<(usize, bool), String> {
    let (name, direction) = spec.split_once(':').unwrap_or((spec, "asc"));
    let descending = match direction {
        "asc" => false,
        "desc" => true,
        other => {
            return Err(format!(
                "sort '{spec}': direction '{other}' is not asc or desc"
            ));
        }
    };
    let index = columns
        .iter()
        .position(|column| column.name == name)
        .ok_or_else(|| format!("sort '{spec}': no column '{name}'"))?;
    Ok((index, descending))
}

/// Build one cell: the column's filter, or its fallback when the project lacks
/// a view the filter names.
fn cell(
    column: &BoardColumn,
    query: &ColumnQuery,
    tasks: &[Task],
    config: &Config,
    readiness: &Readiness,
) -> Result<Cell, FilterError> {
    let filter = query.active(config);
    filter.check_statuses(&config.tasks.status)?;
    filter.compile(config)?;
    let mut matched = Vec::new();
    for task in tasks {
        if filter.matches_with(task, config, readiness)? {
            matched.push(task);
        }
    }
    if column.top.is_none() {
        return Ok(Cell::Count(matched.len()));
    }
    let mut matched: Vec<Task> = matched.into_iter().cloned().collect();
    default_order_with(&mut matched, config, readiness);
    Ok(Cell::Top(matched.into_iter().next().map(|task| TopTask {
        id: task.id,
        title: task.title,
        file: task.file,
    })))
}

/// Order two cells of one column: counts by number, top cells by title with
/// an empty one first, and a failed or missing cell last in either direction.
fn compare_cells(left: Option<&Cell>, right: Option<&Cell>, descending: bool) -> Ordering {
    let order = match (left, right) {
        (Some(Cell::Count(left)), Some(Cell::Count(right))) => left.cmp(right),
        (Some(Cell::Top(left)), Some(Cell::Top(right))) => {
            let title = |top: &Option<TopTask>| top.as_ref().map(|top| top.title.clone());
            title(left).cmp(&title(right))
        }
        (Some(Cell::Failed(_)) | None, Some(Cell::Failed(_)) | None) => return Ordering::Equal,
        (Some(Cell::Failed(_)) | None, _) => return Ordering::Greater,
        (_, Some(Cell::Failed(_)) | None) => return Ordering::Less,
        _ => Ordering::Equal,
    };
    if descending { order.reverse() } else { order }
}

#[allow(clippy::cast_precision_loss)]
const fn count_f64(count: usize) -> f64 {
    count as f64
}

#[cfg(test)]
#[path = "board_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "board_hide_tests.rs"]
mod hide_tests;
