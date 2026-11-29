//! `[ls]` config: `mt ls` rendering defaults.
//!
//! Filter / sort defaults, the global date format, and the column render
//! order. The column-name vocabulary ([`LS_COLUMNS`]) lives here as the single
//! validated source shared by `[ls.columns]`, `[ls] columns-order`, and any
//! consumer renderer. One column's own settings (its `when` expression) live
//! in [`crate::config::ls_columns`].

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::config::Config;
use crate::config::ls_columns::{ColumnConfig, entry_record, unknown_column};
use crate::config::tasks::FieldConfig;
use crate::config::value_type::ValueType;
use crate::config::views::ViewSpec;
use crate::model::fields;
use crate::problem::Problem;
use crate::sort::validate_sort_spec_with;
use crate::suggest::Unknown;

/// Canonical `mt ls` column names, in built-in render order. This is the single
/// validated vocabulary shared by `[ls.columns]` and `[ls] columns-order` (and
/// any consumer). `slug#` is the stem hash column, `title` the flex column, and
/// `file` (last) the task's source path. `file` is opt-in only, since its cell
/// is never blank and `nonempty()` would pin it permanently visible. The floor
/// gives it `named()` instead.
///
/// `assignee` joins the short scalars ahead of `title` on a third rule again:
/// `contested()`, "do the rows disagree". The other two rules don't fit. The
/// ordinary `nonempty()` test would pin a column onto `mt ls @agent` repeating
/// one name down every row the filter already named. `file`'s `named()` would
/// keep it off a mixed listing, which is the one place it says something.
///
/// All three live as one `when` expression per column in
/// `crates/mindtape/src/config/defaults.toml`, not in Rust. See
/// [`crate::config::ls_columns`].
pub const LS_COLUMNS: [&str; 11] = [
    "slug#", "status", "ready", "priority", "due", "assignee", "title", "why", "children",
    "progress", "file",
];

/// Whether `name` names an `mt ls` column: a built-in [`LS_COLUMNS`] entry, a
/// bare `x-<ns>` field `[tasks.fields]` declares, or a dotted path into a
/// declared record.
///
/// A column needs a declaration, always. The vocabulary refuses a bare `x-`
/// field the config does not declare. It refuses a dotted path whose root it
/// does not declare, and one whose leaf the declared type does not carry. It
/// refuses a declared record root too, and a list of records, because
/// `--columns x-goals` would print an empty column. [`unknown_column`] supplies
/// the words for every refusal.
///
/// A declared core field is no column either. `[tasks.fields.kind]` narrows a
/// field the task model owns, and the `x-` cell renderer reads `task.extras`,
/// which never holds a core field: `--columns kind` would print a blank column
/// under a header. Only an `x-<ns>` name reaches the renderer, so only one is a
/// column.
#[must_use]
pub fn is_column(name: &str, fields: &BTreeMap<String, FieldConfig>) -> bool {
    if LS_COLUMNS.contains(&name) {
        return true;
    }
    fields::is_extra(name) && column_type(name, fields).is_some_and(|ty| entry_record(ty).is_none())
}

/// The type `name` resolves to under the field `[tasks.fields]` declares for
/// its root, or `None` when the config doesn't declare that root or the path
/// misses.
fn column_type<'a>(name: &str, fields: &'a BTreeMap<String, FieldConfig>) -> Option<&'a ValueType> {
    let field = fields.get(fields::root_of(name))?;
    fields::path_type(field.ty.ty(), name)
}

/// Defaults for `mt ls`.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct LsConfig {
    /// Name of the view that drives the default `mt ls` listing when the
    /// caller passes no filter. It falls back to the `[views.default]` view
    /// when this is unset, and matches every task when the config declares
    /// neither. Validated at config load.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_view: Option<String>,
    /// Default sort chain for `mt ls` when the caller passes no `--sort`.
    /// Same spec grammar as `--sort`: `"field"` or `"field:asc"` / `"field:desc"`.
    /// Validated at config load. When absent the built-in chain applies.
    pub default_sort: Vec<String>,
    /// Date format for every date column. Tokens, longest match first: `YYYY`
    /// 4-digit year, `YY` 2-digit year, `MMMM` full month name, `MMM`
    /// abbreviated month, `MM` zero-padded month, `M` bare month, `DD`
    /// zero-padded day, `D` bare day. Other characters print as written.
    /// Absent prints ISO `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_format: Option<String>,
    /// Per-column display settings, keyed by column name. The built-in
    /// defaults set `when` on every column. A column with no `when` never
    /// renders.
    // The embedded floor lists every column in `LS_COLUMNS`, so an entry
    // missing here is one a config layer deleted.
    pub columns: BTreeMap<String, ColumnConfig>,
    /// Explicit column order and selection: when set, only the listed
    /// columns render, in that order. Empty (the default) keeps the built-in
    /// column set and order.
    pub columns_order: Vec<String>,
    /// Glyph, color and label for the ready and blocked states in the `READY`
    /// column. An unset key takes the built-in default.
    pub ready: ReadyConfig,
    /// Color for the overdue due-date accent. Defaults to `"red"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overdue_color: Option<String>,
    /// Ordered auto-activation rules applied to a bare `mt ls` (no CLI
    /// filter, no `@view`): the first rule whose condition holds (or that
    /// has none) wins and supplies its filter, sort, and columns.
    pub rules: Vec<LsRule>,
    /// Whether the `slug#` and `file` cells carry terminal hyperlinks: `auto`,
    /// `always`, or `never` (the default). `--hyperlinks` overrides it for one
    /// run.
    pub hyperlinks: HyperlinkChoice,
    /// URI that a row's `slug#` and `file` cells link to. `mt` replaces `{abs}`
    /// with the task's absolute path as it follows `file://`, such as
    /// `/C:/proj/tasks/a.typ`, and `{rel}` with the path the `file` column
    /// shows. Both use `/` and percent-encode a space or any other character a
    /// URI can't hold. Defaults to `file://{abs}`. Point it at another scheme,
    /// such as an editor's URI handler, to open the task there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hyperlink_target: Option<String>,
    /// Fields that `contains()` searches when a call names none, in order.
    /// Takes any filter field name, plus `body`, `note` and `tags`. Empty (the
    /// default) searches `title`, `id` and `body`. A call that specifies its
    /// field, such as `contains("x", note)`, ignores this key. An unknown name
    /// is a config error.
    // `deserialize_contains_fields` checks each name against
    // `crate::model::fields::is_contains_field` at config load.
    #[serde(deserialize_with = "deserialize_contains_fields")]
    pub contains_fields: Vec<String>,
}

/// Deserialize `[ls] contains-fields`, rejecting any name outside
/// `crate::model::fields::is_contains_field`'s vocabulary, the same one an
/// explicit `contains("x", field)` call validates against. It runs only when
/// the key is present. A missing key keeps the struct-level `#[serde(default)]`
/// empty vec, which is silently valid. A bad name surfaces as a config parse
/// error at load, naming the field and the valid set, rather than a silently
/// ignored entry.
fn deserialize_contains_fields<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let names = Vec::<String>::deserialize(deserializer)?;
    for name in &names {
        if !crate::model::fields::is_contains_field(name) {
            return Err(serde::de::Error::custom(format!(
                "ls.contains-fields: unknown field: {}; use one of {}",
                crate::config::quote(name),
                crate::model::fields::contains_field_names().join(", ")
            )));
        }
    }
    Ok(names)
}

/// Whether the `slug#` and `file` cells carry OSC 8 hyperlinks to the row's
/// `hyperlink-target`. The `--hyperlinks` flag takes the same values.
///
/// A terminal without OSC 8 support can print the escape sequence as visible
/// text, and no terminal reports whether it supports OSC 8. The default is
/// `never`.
// The CLI crate mirrors this enum one-to-one as
// `crate::render::link::HyperlinkChoice`, because only that crate depends on
// `clap`.
#[derive(
    Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum HyperlinkChoice {
    /// Enable hyperlinks only when stdout is a TTY and `TERM` is not `dumb`.
    Auto,
    /// Always emit OSC 8 hyperlink sequences.
    Always,
    /// Never emit hyperlink sequences.
    #[default]
    Never,
}

/// One `[[ls.rules]]` entry.
///
/// The first rule (top to bottom) whose `condition` holds, or that omits
/// `condition` entirely, drives the default `mt ls` listing. Its effective
/// facets are `import-views` composed left to right (per-facet last wins),
/// then any manual `filter`, `sort` or `columns` override (highest
/// precedence). All fields are optional. A rule with none of them still
/// matches (by an absent `condition`) but contributes no facets.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct LsRule {
    /// Shown in the trailer and the JSON envelope's `applied.rule`. Falls
    /// back to the condition text when unset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Condition expression over environment predicates such as
    /// `on_branch`, `env`, `weekday`, and `now`. Absent means the rule always
    /// matches.
    #[schemars(extend("x-expression" = "condition"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    /// Ordered list of views to import facets from, composed left-to-right
    /// (later entries win on conflict). Each entry is a view name (`"view"`,
    /// importing its filter, sort, and columns) or a scoped form
    /// (`"view(filter, sort)"`) naming just the facets to import.
    pub import_views: Vec<String>,
    /// Manual filter override. It has the highest precedence for the filter facet.
    /// Same grammar as `[views]`, and may use `@view` / `in_view`.
    #[schemars(extend("x-expression" = "filter"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    /// Manual sort override. It has the highest precedence for the sort facet.
    /// Same spec grammar as `--sort`, and an entry may splice `@view`.
    pub sort: Vec<String>,
    /// Manual column list. It has the highest precedence for the columns facet.
    /// An entry may reference a view's columns with `@view`.
    pub columns: Vec<String>,
}

/// Which facets an `import-views` entry contributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facet {
    /// The filter facet.
    Filter,
    /// The sort facet.
    Sort,
    /// The columns facet.
    Columns,
}

impl Facet {
    /// Every facet, in the order the trailer and the docs name them. What a
    /// bare `import-views` entry selects, and what an explicit `@view` filter
    /// argument overrides.
    pub const ALL: [Self; 3] = [Self::Filter, Self::Sort, Self::Columns];
}

/// One resolved `import-views` entry: the view it names, plus which facets it
/// contributes. A bare `"view"` entry selects all three. `"view(sort,
/// columns)"` selects a subset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportView {
    /// The named view.
    pub view: String,
    /// Facets this entry contributes, in declaration order (may repeat, and the
    /// caller composing facets treats that as harmless).
    pub facets: Vec<Facet>,
}

/// Parse one `import-views` entry: `"view"` (all facets) or `"view(facet,
/// ...)"` (a selector subset of `filter` / `sort` / `columns`).
///
/// # Errors
/// Returns a message for an empty entry, a missing view name, an unterminated
/// selector, an empty selector (`"view()"`, where dropping the parens selects
/// all facets), or an unknown facet name.
pub fn parse_import_view(entry: &str) -> Result<ImportView, String> {
    let entry = entry.trim();
    if entry.is_empty() {
        return Err("empty import-views entry".to_owned());
    }
    let Some((view, rest)) = entry.split_once('(') else {
        return Ok(ImportView {
            view: entry.to_owned(),
            facets: Facet::ALL.to_vec(),
        });
    };
    let view = view.trim();
    if view.is_empty() {
        return Err(format!(
            "malformed import-views entry: {}: missing view name",
            crate::config::quote(entry)
        ));
    }
    let Some(inner) = rest.strip_suffix(')') else {
        return Err(format!(
            "malformed import-views entry: {}: missing closing parenthesis",
            crate::config::quote(entry)
        ));
    };
    let inner = inner.trim();
    if inner.is_empty() {
        return Err(format!(
            "malformed import-views entry: {}: empty facet list, drop the parentheses to take all facets",
            crate::config::quote(entry)
        ));
    }
    let mut facets = Vec::new();
    for part in inner.split(',') {
        let part = part.trim();
        let facet = match part {
            "filter" => Facet::Filter,
            "sort" => Facet::Sort,
            "columns" => Facet::Columns,
            other => {
                return Err(format!(
                    "unknown import-views facet: {} in {}: use filter, sort or columns",
                    crate::config::quote(other),
                    crate::config::quote(entry)
                ));
            }
        };
        facets.push(facet);
    }
    Ok(ImportView {
        view: view.to_owned(),
        facets,
    })
}

/// Validate every `[[ls.rules]]` entry. `condition` parses in the condition
/// grammar, which already rejects a task-field identifier or an unknown
/// predicate (see [`crate::filter::condition::Condition::parse`]). Each
/// `import-views` entry parses and names a declared view. A manual `filter`
/// parses, and its `@view` / `in_view` references resolve. A manual `sort` or
/// `columns` entry is either a legal spec or an `@view` reference that
/// resolves. Returns one message per problem, prefixed `ls.rules[<i>]`.
///
/// A rule can only ever be a *sink* in the view-reference graph, since nothing
/// can `import-views` or `@`-reference a rule back. So it cannot participate in
/// a cycle. [`crate::config::views::validate_views`] already guarantees the
/// views-only graph is acyclic, which is all the acyclicity this needs.
#[must_use]
pub fn validate_ls_rules(rules: &[LsRule], views: &BTreeMap<String, ViewSpec>) -> Vec<Problem> {
    validate_ls_rules_with(rules, &Config::default(), views)
}

/// [`validate_ls_rules`] over a project's config too, so a rule's sort may
/// reference a scalar derived field or an `x-<ns>` path its declared type
/// carries.
#[must_use]
pub fn validate_ls_rules_with(
    rules: &[LsRule],
    config: &Config,
    views: &BTreeMap<String, ViewSpec>,
) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (index, rule) in rules.iter().enumerate() {
        validate_rule(
            &format!("ls.rules[{index}]"),
            rule,
            views,
            config,
            &mut problems,
        );
    }
    problems
}

/// One rule's problems, under the dotted path `prefix`.
fn validate_rule(
    prefix: &str,
    rule: &LsRule,
    views: &BTreeMap<String, ViewSpec>,
    config: &Config,
    problems: &mut Vec<Problem>,
) {
    validate_condition(prefix, rule, problems);
    validate_import_views(prefix, rule, views, problems);
    validate_manual_filter(prefix, rule, views, problems);
    problems.extend(validate_view_spliced(
        prefix,
        "sort",
        &rule.sort,
        views,
        |spec| validate_sort_spec_with(spec, config),
    ));
    problems.extend(validate_view_spliced(
        prefix,
        "columns",
        &rule.columns,
        views,
        |col| {
            if is_column(col, &config.tasks.fields) {
                Ok(())
            } else {
                Err(unknown_column(col, &config.tasks.fields))
            }
        },
    ));
}

/// An `unknown view` problem for `name`, with the declared views to choose from.
fn unknown_view(name: &str, views: &BTreeMap<String, ViewSpec>) -> Problem {
    Problem::new(format!("unknown view: {}", crate::config::quote(name)))
        .with(Unknown::among(name, views.keys().map(String::as_str)))
}

fn validate_condition(prefix: &str, rule: &LsRule, problems: &mut Vec<Problem>) {
    if let Some(condition) = &rule.condition
        && let Err(err) = crate::filter::condition::Condition::parse(condition)
    {
        problems.push(Problem::new(format!("{prefix}.condition: {err}")));
    }
}

fn validate_import_views(
    prefix: &str,
    rule: &LsRule,
    views: &BTreeMap<String, ViewSpec>,
    problems: &mut Vec<Problem>,
) {
    for entry in &rule.import_views {
        match parse_import_view(entry) {
            Ok(parsed) if !views.contains_key(&parsed.view) => {
                problems.push(
                    unknown_view(&parsed.view, views).under(&format!("{prefix}.import-views")),
                );
            }
            Ok(_) => {}
            Err(msg) => problems.push(Problem::new(format!("{prefix}.import-views: {msg}"))),
        }
    }
}

fn validate_manual_filter(
    prefix: &str,
    rule: &LsRule,
    views: &BTreeMap<String, ViewSpec>,
    problems: &mut Vec<Problem>,
) {
    let Some(filter) = &rule.filter else {
        return;
    };
    match crate::filter::Filter::parse(filter) {
        Ok(parsed) => {
            for target in parsed.view_refs() {
                if !views.contains_key(&target) {
                    problems.push(unknown_view(&target, views).under(&format!("{prefix}.filter")));
                }
            }
        }
        Err(err) => problems.push(Problem::new(format!("{prefix}.filter: {err}"))),
    }
}

/// Validate a manual `sort` / `columns` override chain: each entry is either
/// an `@view` splice (must resolve) or a literal spec checked by `check_spec`.
/// Returns one message per problem, prefixed `<prefix>.<facet>`.
fn validate_view_spliced(
    prefix: &str,
    facet: &str,
    entries: &[String],
    views: &BTreeMap<String, ViewSpec>,
    check_spec: impl Fn(&str) -> Result<(), Problem>,
) -> Vec<Problem> {
    let mut problems = Vec::new();
    for entry in entries {
        if let Some(name) = entry.strip_prefix('@') {
            if !views.contains_key(name) {
                problems.push(unknown_view(name, views).under(&format!("{prefix}.{facet}")));
            }
        } else if let Err(msg) = check_spec(entry) {
            problems.push(msg.under(&format!("{prefix}.{facet}")));
        }
    }
    problems
}

/// Glyph, color and label for the ready and blocked states in the `READY`
/// column. An omitted key takes the built-in default.
// One block covers both states, outside `[ls.columns.ready]`, because
// `ColumnConfig` carries only `when`. An omitted key falls back to the
// embedded floor, then to the renderer's literal fallback.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct ReadyConfig {
    /// Glyph shown for a ready (unblocked, non-terminal) task.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ready_glyph: Option<String>,
    /// Color for the ready state: a named ANSI color or `#RRGGBB`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ready_color: Option<String>,
    /// Display label for the ready state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ready_label: Option<String>,
    /// Glyph shown for a blocked task.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked_glyph: Option<String>,
    /// Color for the blocked state: a named ANSI color or `#RRGGBB`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked_color: Option<String>,
    /// Display label for the blocked state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked_label: Option<String>,
}

#[cfg(test)]
#[path = "ls_tests.rs"]
mod tests;
