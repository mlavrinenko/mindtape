//! `Mindtape` domain library: a per-file, daemon-free task tracker over Typst.
//!
//! Tasks are one-per-file Typst artifacts (`#show: task.with(...)`). `Mindtape`
//! discovers them under the configured roots, live-evaluates each via
//! [`typst_harvest`], projects the harvested marker into a [`Task`], and offers
//! a filter-expression query language and config-driven validation.
//!
//! The CLI is a thin wrapper over this crate. Other tools (such as speconaut)
//! can depend on it directly.

// `disallowed-methods` in `clippy.toml` bans `std::fs::write`/`File::create`
// outside `fs_atomic::write_atomic`; unit tests (this crate's own `cfg(test)`
// build) build throwaway fixtures with the plain calls instead of the
// primitive they exist to pin.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

pub mod allow;
pub mod at;
pub mod body;
pub mod collect;
pub mod commit;
pub mod config;
mod date;
pub mod emit;
pub mod error_text;
pub mod estimate_queries;
// The Typst expression engine. Nothing outside its tests reads it until the
// filter swap lands, so its items and its re-export are unused in the binary
// that ships.
#[allow(dead_code, unused_imports)]
mod expr;
pub mod filter;
pub mod format;
pub mod fs_atomic;
pub mod fs_canonical;
pub mod git;
pub mod graph;
pub mod import_map;
pub mod link;
pub mod loader;
pub mod model;
pub mod num_text;
pub mod path_text;
pub mod plural;
pub mod prelude_import;
pub mod problem;
pub mod query;
pub mod recur;
pub mod rules;
pub mod shell;
pub mod sort;
pub mod suggest;
pub mod task_source;
pub mod template;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
pub mod validate;
pub mod waits;

pub use at::{AtConfig, AtEntry, AtError, AtFs, DiskFs, Forks, Member, Target};
pub use at::{Board, BoardColumn, BoardSpec, Cell, TopTask};
pub use body::content_gate::{CompiledContentRule, check_content, compile_content_rules};
pub use body::gate::{CompiledRule, GateError, check_headers, compile_rules};
pub use body::{BodyRules, check_body_rules};
pub use commit::expr::CommitExpr;
pub use commit::range::{CommitRange, PastCommit, RangeCommit};
pub use commit::tasks::{CommitStates, ProjectState, StateLoader, StatePlan, StateSource};
pub use commit::tip::check_tip;
pub use commit::{
    ChangedFiles, CommitMessage, CommitMsgError, CommitRecord, RefProblem, TrailerValue,
    parse_message, staged_files, writing_a_merge,
};
pub use config::active_add::{ActiveAddHook, active_add};
pub use config::active_rules::{
    ActiveRule, DerivedField, RuleSection, active_derived, active_rules,
};
pub use config::comments::{CommentsConfig, CommentsError, CommentsPolicy, check_comments, strip};
pub use config::commits::{CommitBreach, CommitRuleSpec, CommitScope, CommitsConfig, check_commit};
pub use config::layers::{
    LayerSource, load_config_layered, load_config_layered_from, load_config_layered_in,
    merged_config_table,
};
pub use config::pack_registry::{PackOrigin, PackTag, RuleOrigin, RuleOriginEntry, pack_tags};
pub use config::resolved::load_config_checked;
pub use config::schema::{SCHEMA_URL, config_schema_json};
pub use config::{
    AddConfig, AstGrepFields, AstGrepQuery, Atom, BUILTIN_PREFIX, Collector, CollectorQuery,
    CollectorSpec, ColumnConfig, Config, ConfigError, DeclaredType, DeriveConfig, DeriveTags, Dict,
    DictCase, DictItem, DictSource, DictSpec, DictValue, Dicts, EstimateConfig, Facet,
    FallbackSeverity, FormatConfig, GoConfig, HyperlinkChoice, ImportView, InteractiveMode,
    LS_COLUMNS, LocalPackage, LsRule, ReadyConfig, RegexQuery, RmConfig, RootConfig, RootSpec,
    SectionSpec, TemplatesConfig, TypstConfig, TypstQuery, ViewSpec, builtin_dict_names,
    column_names, compile_dicts, config_path, embedded_defaults, is_column, load_config,
    parse_config, parse_import_view, returns_of, unknown_column, validate_dicts, validate_views,
};
pub use config::{KeyOrigin, ParamOrigin};
pub use date::pin::{DateOverrideError, init_pinned_today};
pub use date::{DATE_TOKENS, DateToken, days_ago_iso, format_iso, parse_ymd, today_iso, today_ymd};
pub use emit::format::{typ_array, typ_str};
pub use emit::status_value::{STATUS_SHORTCUTS, escape_markup, status_value};
pub use emit::{emit_task, emit_task_with};
pub use filter::condition::{Condition, ConditionError};
pub use filter::condition_env::{ColumnFacts, ConditionEnv};
pub use filter::{DictMiss, Filter, FilterError};
pub use format::format_typst;
pub use fs_atomic::write_atomic;
pub use fs_canonical::{canonical, relative_to};
pub use git::current_branch;
pub use graph::children::{children_violation, unfinished_children};
pub use graph::ready::{
    Blocker, Readiness, ReadyState, blockers_of, unblocked_violation, waits_on,
};
pub use graph::{Cycle, Edge, edges, find_referrer, resolve_edge, toposort};
pub use import_map::{
    EntryKind, ImportReport, MapOptions, Mapped, ReportEntry, map_canonical, slug_from_title,
    stem_for_title,
};
pub use link::scan::{EdgeCall, TargetSpan, link_edges, link_target_spans};
pub use loader::app_dirs::{
    CACHE_HOME_ENV, CONFIG_HOME_ENV, DATA_HOME_ENV, cache_home, config_home, data_home,
};
pub use loader::derive::RootDeriver;
pub use loader::{
    LoadError, LoadOutcome, LoadWarning, NotVisible, PRELUDE, PRELUDE_SNAPSHOTS, PRELUDE_SUPPORTED,
    PRELUDE_VERSION, PreludeSnapshot, apply_declared, apply_field_policy, apply_retired, find_root,
    load_project, package_overrides, package_root, prelude_is_older, prelude_manifest,
    prelude_snapshot, prelude_supports, project_is_worktree, root_task_sources,
    unsupported_prelude_version, visible_task_sources, visible_typ_files, with_packages,
    would_be_visible,
};
pub use loader::{Loaded, load_many, load_one, map_parallel};
pub use model::canonical::CanonicalTask;
pub use model::collection::collection_names;
pub use model::fields::{
    FieldValue, derived_extra, derived_type, extra, extra_type, field_names, is_derived, path_type,
    root_of,
};
pub use model::handle::{Resolution, StemHashes};
pub use model::marker::ShapeError;
pub use model::reference::{Base, RefError, Resolved, Via, is_path_ref, resolve_ref};
pub use model::task_spans::TaskCallSpans;
pub use model::writable::{
    self, ExtraField, FieldOp, ListSource, Shape, Writable, WritableError, WritableField,
};
pub use model::{
    Status, Task, is_history_pointer, normalize_link, relative_target, resolve_link_path,
};
pub use num_text::format_num;
pub use path_text::{display_path, init_path_separator, slash_path};
pub use plural::{count, plural};
pub use problem::Problem;
pub use query::Query;
pub use rules::{CheckSpec, RuleSpec};
pub use sort::{default_order, default_order_with, sort_by_specs};
pub use suggest::{Unknown, nearest};
pub use task_source::{RESERVED_COMPONENTS, TaskPath, TaskPathKind, TaskSource};
pub use template::add_slots::{
    RequiredSlot, inherit_field_choices, required_core_slots, template_fields,
};
pub use template::check::{
    TemplateHome, TemplateSources, code_span_examples, template_breaches, template_failure,
    unfillable_slots,
};
pub use template::{
    FillError, FillMode, LinkValue, RawValue, SlotKind, SlotSpec, discover_slots, fill,
    fill_defaults, fill_examples, fill_partial, fill_with, parse_string_array,
};
pub use validate::candidate::{
    Candidate, Checked, check_candidate, check_candidates, check_candidates_add, field_candidate,
    harvest_candidate, policy_candidate, reads_set_breach, retired_candidate,
};
pub use validate::severity::Severity;
pub use validate::{Location, Violation, ViolationKind, validate};

/// Retain the tasks matching `filter`. `None` keeps them all. `config` resolves
/// a declared field's value for a comparison. `readiness` answers the
/// `ready` / `blocked` predicates, and the caller must compute it over the full
/// set before any narrowing (pass [`Readiness::empty`] when no set context
/// applies).
///
/// # Errors
/// Returns [`FilterError`] if the filter references an unknown field.
pub fn select(
    tasks: Vec<Task>,
    filter: Option<&Filter>,
    config: &Config,
    readiness: &Readiness,
) -> Result<Vec<Task>, FilterError> {
    let Some(filter) = filter else {
        return Ok(tasks);
    };
    filter.check_declared(config)?;
    let mut kept = Vec::new();
    for task in tasks {
        if filter.matches_with(&task, config, readiness)? {
            kept.push(task);
        }
    }
    Ok(kept)
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
