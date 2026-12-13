//! Default list ordering and the configurable sort comparator, shared by `list`
//! (when the caller gives no `--sort`) and the sort field definitions used by
//! the `--sort` flag. [`default_order_with`] honours `config.ls.default_sort`.

use std::cmp::{Ordering, Reverse};

use crate::config::ls_columns;
use crate::config::{CollectorSpec, Config, Shape};
use crate::graph::ready::{Readiness, ReadyState};
use crate::model::Task;
use crate::model::collection;
use crate::model::fields::{self as fields, FieldValue};
use crate::num_text::format_num;
use crate::problem::Problem;
use crate::suggest::Unknown;

/// Whether `--sort` and `[ls] default-sort` accept `name`: every
/// [`crate::model::fields::FIELDS`] entry, every `x-<ns>` extension slot, every
/// collection whose entries are text (`tags`), plus `ready` (a computed rank,
/// not a `Task` field, see [`ready_rank`]). A scalar value orders like a core
/// field, a list by its joined text, and a dict as missing. A name this rejects
/// while [`no_order`] explains it is a list of records, which has no text to
/// join.
///
/// The registry derives the list rather than storing it, so a field or property
/// wired into the registry is sortable by construction. No second list has to
/// remember it, which is the drift that left `assignee` and `reviewed` silently
/// unsortable before the registry existed.
///
/// Two of them read the dependency graph rather than the task's own
/// properties: `topo` (dependency level, ascending is a topological order)
/// and `blocks` (how many tasks it transitively unblocks). Both are levels,
/// not linear positions, so they tie and a following spec breaks the tie:
/// `--sort topo --sort derived.priority:desc` is graph order with the score
/// inside a layer. See [`crate::graph::dep_rank`].
#[must_use]
pub fn is_sort_field(name: &str) -> bool {
    name == "ready"
        || collection::collection(name).is_some_and(|field| field.entries.is_text())
        || fields::get(name).is_some()
        || fields::is_extra(name)
}

/// The refusal for a sort name whose value has no order, or `None` when the
/// name is no such collection. A collection of records is the case: it doesn't
/// hold text to join. Its refusal states what the field holds, where a
/// misspelled name would list the nearest field instead.
#[must_use]
pub fn no_order(field: &str) -> Option<String> {
    collection::collection(field)?.no_order()
}

/// [`is_sort_field`] over a project's config too. A scalar derived field
/// sorts, while a list or record does not. An `x-<ns>` path sorts only when
/// the type `[tasks.fields]` declares for its leaf is a scalar or a list. A
/// record has no order, so a sort on it would order by nothing.
#[must_use]
pub fn is_sort_field_with(name: &str, config: &Config) -> bool {
    if fields::is_derived(name) {
        return fields::derived_type_in(&config.tasks.collectors, name)
            .is_some_and(crate::config::Shape::is_scalar);
    }
    if fields::is_extra(name) {
        return leaf_sorts(config, name);
    }
    is_sort_field(name)
}

/// Whether the type `[tasks.fields]` declares for `name`'s leaf has an order: a
/// scalar, or a list by its joined text. A record has none, and a path the
/// declared type does not carry, or a root it does not declare, has no value at
/// all.
fn leaf_sorts(config: &Config, name: &str) -> bool {
    fields::extra_type(config, name)
        .and_then(|ty| fields::path_type(ty, name))
        .is_some_and(|leaf| leaf.is_scalar() || leaf.is_list())
}

/// The next step for a sort name whose declared `x-` type has no order. A
/// record root gets a leaf that sorts, in the words the `--columns` refusal
/// uses. `None` when the name is not a declared record root, or when no leaf of
/// it sorts.
#[must_use]
pub fn sort_leaf_hint(field: &str, config: &Config) -> Option<String> {
    let ty = fields::extra_type(config, field)?;
    let leaf = fields::path_type(ty, field)?;
    if !matches!(leaf.resolved(), Shape::Record(..)) {
        return None;
    }
    let leaf = ls_columns::leaf_path(field, leaf, &|path| is_sort_field_with(path, config))?;
    Some(ls_columns::leaf_hint(&leaf))
}

/// Validate a single sort spec (`"field"`, `"field:asc"`, or `"field:desc"`).
///
/// # Errors
/// Returns a message string if [`is_sort_field`] rejects the field, or if a
/// `:` suffix is anything but `asc`/`desc`. The function refuses a misspelled
/// direction rather than reading it as ascending.
pub fn validate_sort_spec(spec: &str) -> Result<(), Problem> {
    validate_sort_spec_with(spec, &Config::default())
}

/// [`validate_sort_spec`] over a project's config too. The function refuses a
/// derived list or record with its type, since only a scalar orders, and an
/// `x-<ns>` path the declared type does not carry.
///
/// # Errors
/// As [`validate_sort_spec`].
pub fn validate_sort_spec_with(spec: &str, config: &Config) -> Result<(), Problem> {
    let (field, direction) = spec
        .split_once(':')
        .map_or((spec, None), |(field, direction)| (field, Some(direction)));
    if fields::is_derived(field) {
        match fields::derived_type_in(&config.tasks.collectors, field) {
            Some(ty) if ty.is_scalar() => {}
            Some(ty) => {
                return Err(Problem::new(format!(
                    "sort field {} is {}; only a scalar sorts",
                    crate::config::quote(field),
                    ty.describe()
                )));
            }
            None => return Err(unknown_sort_field(field)),
        }
    } else if let Some(problem) = no_order(field) {
        return Err(Problem::new(problem));
    } else if !is_sort_field_with(field, config) {
        return Err(unknown_sort_field_with(field, config));
    }
    match direction {
        None | Some("asc" | "desc") => Ok(()),
        Some(other) => Err(Problem::new(format!(
            "unknown sort direction: {}: use asc or desc",
            crate::config::quote(other)
        ))),
    }
}

/// The core field names `--sort` accepts besides the `x-<ns>` slots: every
/// registry field, every collection of text, then `ready`. What a did-you-mean
/// for a misspelled field searches.
#[must_use]
pub fn sort_fields() -> Vec<&'static str> {
    let mut names: Vec<&str> = fields::FIELDS.iter().map(|def| def.name).collect();
    names.extend(
        collection::COLLECTIONS
            .iter()
            .filter(|collection| collection.entries.is_text())
            .map(|collection| collection.name),
    );
    names.push("ready");
    names
}

/// [`sort_fields`] plus every scalar derived field's name, for a did-you-mean
/// that can suggest one.
#[must_use]
pub fn sort_fields_with(collectors: &[CollectorSpec]) -> Vec<String> {
    let mut names: Vec<String> = sort_fields().into_iter().map(str::to_owned).collect();
    names.extend(
        collectors
            .iter()
            .filter(|spec| spec.returns.is_scalar())
            .map(|spec| format!("derived.{}", spec.name)),
    );
    names
}

/// The `--sort` / `[ls] default-sort` error for an unrecognised field.
fn unknown_sort_field(field: &str) -> Problem {
    unknown_field_problem(field).with(Unknown::near(field, &sort_fields()))
}

/// The `unknown sort field` problem for `field`, before any next step.
fn unknown_field_problem(field: &str) -> Problem {
    Problem::new(format!(
        "unknown sort field: {}",
        crate::config::quote(field)
    ))
}

/// The field that replaces a removed core sort name, when the project declares
/// it. `assignee` and `difficulty` left the core for a declared `x-` field, and
/// `priority` left it for the `derived.priority` collector. A sort on any of
/// them points at the replacement instead of the core-field list.
#[must_use]
pub fn removed_sort_replacement(field: &str, config: &Config) -> Option<&'static str> {
    match field {
        "assignee" => config.tasks.declares("x-assignee").then_some("x-assignee"),
        "difficulty" => config
            .tasks
            .declares("x-difficulty")
            .then_some("x-difficulty"),
        "priority" => config
            .tasks
            .collectors
            .iter()
            .any(|spec| spec.name == "priority")
            .then_some("derived.priority"),
        "due" => config.tasks.declares("x-due").then_some("x-due"),
        _ => None,
    }
}

/// The next step for an `x-` sort name whose root `[tasks.fields]` does not
/// declare: the table to add. `None` when the config declares the root, or when
/// the name is no `x-` path.
#[must_use]
pub fn undeclared_root_hint(field: &str, config: &Config) -> Option<String> {
    if !field.starts_with("x-") {
        return None;
    }
    let root = field.split_once('.').map_or(field, |(root, _)| root);
    (!config.tasks.fields.contains_key(root))
        .then(|| format!("declare [tasks.fields.{root}] first"))
}

/// The next step for an `x-` sort name whose declared type does not carry the
/// path: the type as the config spells it, in the words the filter refusal
/// uses. `None` when the type carries the path, or when the config doesn't
/// declare a type for the root.
#[must_use]
pub fn declared_type_hint(field: &str, config: &Config) -> Option<String> {
    if fields::carries_path(config, field) {
        return None;
    }
    let ty = fields::extra_type(config, field)?;
    Some(crate::filter::declared_type_hint(
        fields::root_of(field),
        &ty.describe(),
    ))
}

/// [`unknown_sort_field`] over a project's config. A record root gets a leaf
/// that sorts. An `x-` root the config does not declare gets the table to add,
/// and a path its declared type does not carry gets the type. No core field can
/// be a useful suggestion for either.
fn unknown_sort_field_with(field: &str, config: &Config) -> Problem {
    let hint = removed_sort_replacement(field, config)
        .map(|replacement| format!("use {replacement} instead"))
        .or_else(|| sort_leaf_hint(field, config))
        .or_else(|| undeclared_root_hint(field, config))
        .or_else(|| declared_type_hint(field, config));
    match hint {
        Some(hint) => unknown_field_problem(field).hint(hint),
        None => unknown_sort_field(field),
    }
}

/// Sort `tasks` by `specs` with a stable multi-key sort that applies the last
/// spec first. Each spec is `"field"`, `"field:asc"`, or `"field:desc"`.
///
/// # Errors
/// Returns a message string if any spec references an unknown field.
pub fn sort_by_specs(
    tasks: &mut [Task],
    specs: &[String],
    config: &Config,
    readiness: &Readiness,
) -> Result<(), String> {
    for spec in specs.iter().rev() {
        validate_sort_spec_with(spec, config).map_err(|problem| problem.text)?;
        let (field, descending) = parse_spec(spec);
        tasks.sort_by(|l, r| {
            let ord = compare_field(l, r, field, config, readiness);
            if descending { ord.reverse() } else { ord }
        });
    }
    Ok(())
}

/// Split a validated spec into its field and direction. Every caller runs
/// [`validate_sort_spec`] first, so a suffix here is `asc` or `desc`. The
/// wildcard arm only keeps the function total.
fn parse_spec(spec: &str) -> (&str, bool) {
    match spec.split_once(':') {
        Some((field, "desc")) => (field, true),
        Some((field, _)) => (field, false),
        None => (spec, false),
    }
}

/// Compare two tasks on `field` ascending. Callers reverse the result for a
/// descending spec.
///
/// `status` and `ready` need config- or readiness-aware ordering that a raw
/// field value can't express: legend position and readiness band. They stay
/// special-cased. Every other field falls through to the shared registry,
/// including any field added to [`crate::model::fields::FIELDS`] later.
fn compare_field(
    left: &Task,
    right: &Task,
    field: &str,
    config: &Config,
    readiness: &Readiness,
) -> Ordering {
    match field {
        "status" => status_index(left, config).cmp(&status_index(right, config)),
        "ready" => ready_rank(left, readiness).cmp(&ready_rank(right, readiness)),
        _ => cmp_field_value(
            &registry_value(left, field, config),
            &registry_value(right, field, config),
        ),
    }
}

/// A field's value from the shared [`crate::model::fields`] registry, or an
/// `x-<ns>` slot's value from [`crate::model::fields::extra`], read by the type
/// `[tasks.fields]` declares and walking a dotted record path. Returns `Missing`
/// when `field` is neither, and for a dict, which has no sort value. `--sort`
/// never reaches the first case, because `sort_by_specs` validates every spec
/// first and [`compare_field`] intercepts the one other sort name, `ready`.
fn registry_value(task: &Task, field: &str, config: &Config) -> FieldValue {
    if let Some(field) = collection::collection(field) {
        return (field.get)(task);
    }
    if fields::is_derived(field) {
        return fields::derived(task, field, config).unwrap_or(FieldValue::Missing);
    }
    if fields::is_extra(field) {
        let ty = fields::extra_type(config, field);
        return match fields::extra(task, field, ty) {
            FieldValue::Record(_) => FieldValue::Missing,
            value => value,
        };
    }
    fields::get(field).map_or(FieldValue::Missing, |def| (def.get)(task, config))
}

/// Compare two resolved field values for `--sort`, ascending: numbers
/// numerically, strings lexicographically (ISO-correct for dates), and a
/// missing value after every present one. Every field orders missing values the
/// same way. `sort_by_specs` reverses the whole comparison for `:desc`. There a
/// missing value sorts first.
///
/// Both values come from the same field name, and a core field's values hold
/// the same variant when both are present. An `x-<ns>` slot may hold a number
/// on one task and text or a list on another, and those tie. A list is the one
/// exception. It orders by its joined text against anything, which keeps a
/// list field sorting consistently rather than tying every pair.
fn cmp_field_value(left: &FieldValue, right: &FieldValue) -> Ordering {
    match (left, right) {
        (FieldValue::Missing, FieldValue::Missing) => Ordering::Equal,
        (FieldValue::Missing, _) => Ordering::Greater,
        (_, FieldValue::Missing) => Ordering::Less,
        (FieldValue::Num(low), FieldValue::Num(high)) => {
            low.partial_cmp(high).unwrap_or(Ordering::Equal)
        }
        (FieldValue::Str(left), FieldValue::Str(right)) => left.cmp(right),
        (FieldValue::Bool(left), FieldValue::Bool(right)) => left.cmp(right),
        (FieldValue::List(_), _) | (_, FieldValue::List(_)) => {
            joined_text(left).cmp(&joined_text(right))
        }
        _ => Ordering::Equal,
    }
}

/// The text a list orders by. A list joins its elements with a space, text
/// stands as written, a number renders canonically, and a record has none.
fn joined_text(value: &FieldValue) -> String {
    match value {
        FieldValue::Str(text) => text.clone(),
        FieldValue::Num(num) => format_num(*num),
        FieldValue::Bool(flag) => flag.to_string(),
        FieldValue::List(items) => items.iter().map(joined_text).collect::<Vec<_>>().join(" "),
        FieldValue::Record(_) | FieldValue::Missing => String::new(),
    }
}

/// Sort `tasks` into the default order with no readiness signal (every task
/// settled). See [`default_order_with`].
pub fn default_order(tasks: &mut [Task], config: &Config) {
    default_order_with(tasks, config, &Readiness::empty());
}

/// Sort `tasks` into the default order.
///
/// When `config.ls.default_sort` holds a chain, [`sort_by_specs`] applies it
/// (validated at load). Otherwise the built-in chain applies: ready work first
/// (ready → blocked → settled), then the `derived.priority` score descending,
/// status lifecycle, id as stable tiebreak.
///
/// Compute `readiness` over the full loaded set (see [`Readiness::compute`]).
/// Pass [`Readiness::empty`] when no set context applies.
pub fn default_order_with(tasks: &mut [Task], config: &Config, readiness: &Readiness) {
    if !config.ls.default_sort.is_empty() {
        // Validated at config load — errors here are unreachable.
        let _ = sort_by_specs(tasks, &config.ls.default_sort, config, readiness);
        return;
    }
    // Decorate: resolve one key per task, then order the keys. Resolving a key
    // inside the comparator instead re-reads a collector's score on every
    // comparison, which is `n log n` reads where `n` will do.
    tasks.sort_by_cached_key(|task| DefaultKey::of(task, config, readiness));
}

/// One task's place in the default order, resolved once.
///
/// The fields are the chain's keys in order: readiness band, the
/// `derived.priority` score descending, status lifecycle, id.
/// Each pair's leading `u8` carries that key's missing-value rule, so the
/// derived `Ord` reproduces the comparator the chain ran per comparison.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct DefaultKey {
    ready: u8,
    /// `0` for a missing score, `1` for a present one, then the value
    /// descending.
    priority: (u8, Option<Reverse<SortF64>>),
    status: usize,
    id: String,
}

impl DefaultKey {
    fn of(task: &Task, config: &Config, readiness: &Readiness) -> Self {
        Self {
            ready: ready_rank(task, readiness),
            priority: match priority_value(task, config) {
                Some(value) => (1, Some(Reverse(SortF64(value)))),
                None => (0, None),
            },
            status: status_index(task, config),
            id: task.id.clone(),
        }
    }
}

/// An `f64` ordered by `partial_cmp`, with a NaN comparing equal to everything.
///
/// That is the rule the sort's numeric comparators already used. Config
/// validation rejects a formula whose range spans a division by zero, so a
/// score cannot be NaN in practice.
#[derive(Clone, Copy, PartialEq)]
struct SortF64(f64);

impl Eq for SortF64 {}

impl PartialOrd for SortF64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SortF64 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.partial_cmp(&other.0).unwrap_or(Ordering::Equal)
    }
}

/// Sort rank for a task's readiness: ready (0) before blocked (1) before settled
/// (2). The default view puts work you can start at the top.
#[must_use]
pub fn ready_rank(task: &Task, readiness: &Readiness) -> u8 {
    match readiness.state(task) {
        ReadyState::Ready => 0,
        ReadyState::Blocked => 1,
        ReadyState::Settled => 2,
    }
}

/// Position of a task's status in the configured lifecycle. An unknown or
/// missing status sorts last.
#[must_use]
pub fn status_index(task: &Task, config: &Config) -> usize {
    match &task.status {
        Some(status) => config
            .tasks
            .status
            .entries
            .iter()
            .position(|entry| entry.value == status.name)
            .unwrap_or(usize::MAX),
        None => usize::MAX,
    }
}

/// The `derived.priority` collector's value for `task`, when the project
/// declares one. The core carries no priority. The built-in order ranks by the
/// score the project's own collector computes.
#[must_use]
pub fn priority_value(task: &Task, config: &Config) -> Option<f64> {
    match fields::derived(task, "derived.priority", config)? {
        FieldValue::Num(num) => Some(num),
        _ => None,
    }
}

#[cfg(test)]
#[path = "sort_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "sort_compare_tests.rs"]
mod tests_compare;

#[cfg(test)]
#[path = "sort_compare_tests_comparators.rs"]
mod tests_compare_comparators;
