//! Link-kind registry and config: [`LinkKind`], [`LinksConfig`], their rules
//! and the queries over them.
//!
//! The default kinds live in the embedded `mindtape:links` pack
//! (`crates/mindtape/src/packs/links.toml`), read once by [`default_kinds`]. A
//! project's `[[tasks.links.kinds]]` list replaces the pack's whole list. An
//! omitted list keeps the defaults, `kinds = []` allows none, and declaring a
//! list chooses exactly the kinds it names. A kind with a default's name
//! overrides that default's rule.
//!
//! Two roles bind engine behavior without spelling a kind name: `hierarchy`
//! feeds `children`/`progress` and the close guard, and `recurrence` is the
//! edge `mt recur` walks and writes. Each role may sit on at most one kind and
//! only on a `local-task-path` kind. `blocking` drives readiness, toposort and
//! the `blocks` rank. `acyclic` drives cycle checks. [`resolve_kind`],
//! [`kind_names`] and the `*_kinds` helpers are the single lookup layer so no
//! other module hand-rolls a kind match.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::config::links_validate::TargetValidator;

/// A configured behavior a link kind binds to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum LinkRole {
    /// Edges of this kind form the parent relation and feed `children`,
    /// `progress` and the close guard.
    Hierarchy,
    /// The chain `mt recur` walks and follows: edges of this kind link each
    /// occurrence to its predecessor.
    Recurrence,
}

/// The default link kinds from the embedded `mindtape:links` pack, in table
/// order. `mt link` help and `mt _cli --json` hand the same list to the docs.
/// This is the same `tasks.links.kinds` list the embedded config floor layers
/// under a project that omits it.
///
/// # Panics
/// Panics only if the compiled-in config floor fails to parse, which every
/// config load would fail on first.
#[must_use]
pub fn default_kinds() -> &'static [LinkKind] {
    static KINDS: OnceLock<Vec<LinkKind>> = OnceLock::new();
    KINDS.get_or_init(|| load_default_kinds(crate::config::EMBEDDED_FLOOR))
}

/// Avoid recursion through `LinksConfig::default` when reading the pack.
pub(super) fn load_default_kinds(source: &str) -> Vec<LinkKind> {
    #[derive(Deserialize)]
    struct Floor {
        tasks: Tasks,
    }
    #[derive(Deserialize)]
    struct Tasks {
        links: Kinds,
    }
    #[derive(Deserialize)]
    struct Kinds {
        kinds: Vec<LinkKind>,
    }
    let floor: Floor = match toml::from_str(source) {
        Ok(floor) => floor,
        Err(error) => panic!("the embedded config floor is invalid: {error}"),
    };
    floor.tasks.links.kinds
}

/// A resolved per-kind rule records the cardinality cap, note requirement, and
/// whether the kind gates readiness or must stay acyclic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KindRule {
    /// Cardinality cap (max edges of this kind per task). `None` = unbounded.
    pub max: Option<u32>,
    /// Note requirement.
    pub note: NoteRule,
    /// Whether edges of this kind gate readiness (`ready`/`blocked`) and drive
    /// the dependency graph. Applies only to local task targets.
    pub blocking: bool,
    /// Whether edges of this kind must stay acyclic. Applies only to local task
    /// targets.
    pub acyclic: bool,
}

/// Resolve `name`'s effective rule from `config`'s configured kinds: the
/// first kind whose name matches. `None` when no configured kind matches, the
/// unknown-kind case validation and writers reject.
#[must_use]
pub fn resolve_kind(name: &str, config: &LinksConfig) -> Option<KindRule> {
    config
        .kinds
        .iter()
        .find(|kind| kind.name == name)
        .map(LinkKind::rule)
}

/// Every kind name this project accepts, in config order, each name at most
/// once.
///
/// [`resolve_kind`] answers one name at a time, which is all validation needs.
/// A *writer* rejecting a kind before it writes needs the enumeration instead,
/// to list what the config declares and to feed [`crate::suggest`] a candidate
/// set.
/// Unlike [`kinds_matching`], this keeps a non-task kind: `mt link` can write
/// an `edge("discharged-by", …)` as legitimately as a `depends-on`.
#[must_use]
pub fn kind_names(config: &LinksConfig) -> Vec<&str> {
    let mut names = Vec::new();
    for kind in &config.kinds {
        if !names.contains(&kind.name.as_str()) {
            names.push(kind.name.as_str());
        }
    }
    names
}

/// Whether `name`'s targets are local task files, the axis
/// `[[tasks.links.kinds]] validate` sets. A configured kind says so through
/// its validator, and an unknown kind counts as one so it still reports as
/// unresolved-and-unknown rather than silently skipping resolution. Anything
/// else names an artifact outside the backlog, so it takes no part in stem
/// resolution, cardinality, cycle detection, readiness or graph styling.
#[must_use]
pub fn kind_targets_tasks(name: &str, config: &LinksConfig) -> bool {
    config
        .kinds
        .iter()
        .find(|kind| kind.name == name)
        .is_none_or(|kind| kind.validate.targets_tasks())
}

/// Kind names in config order whose [`KindRule`] satisfies `pick`, each name
/// at most once. A kind whose targets are not local tasks never matches:
/// `blocking`/`acyclic` are statements about the task graph, and such a kind's
/// edges are not in it.
fn kinds_matching(config: &LinksConfig, pick: impl Fn(&KindRule) -> bool) -> Vec<&str> {
    let mut seen: Vec<&str> = Vec::new();
    let mut kinds = Vec::new();
    for kind in &config.kinds {
        if seen.contains(&kind.name.as_str()) {
            continue;
        }
        seen.push(kind.name.as_str());
        if kind.validate.targets_tasks() && pick(&kind.rule()) {
            kinds.push(kind.name.as_str());
        }
    }
    kinds
}

/// Kind names that gate readiness: configured kinds with `blocking = true`
/// whose targets are local tasks. The default pack flags `depends-on`.
#[must_use]
pub fn blocking_kinds(config: &LinksConfig) -> Vec<&str> {
    kinds_matching(config, |rule| rule.blocking)
}

/// Kind names that must stay acyclic: configured kinds with `acyclic = true`
/// whose targets are local tasks. The default pack flags `depends-on` and
/// `parent`.
#[must_use]
pub fn acyclic_kinds(config: &LinksConfig) -> Vec<&str> {
    kinds_matching(config, |rule| rule.acyclic)
}

/// The link kinds a task's `links:` edges may use.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct LinksConfig {
    /// Link kinds a task's `links:` edges may use. A declared list replaces the
    /// default kinds whole, `kinds = []` leaves none, and omitting the list
    /// keeps the defaults from the `mindtape:links` pack.
    pub kinds: Vec<LinkKind>,
}

impl Default for LinksConfig {
    fn default() -> Self {
        Self {
            kinds: default_kinds().to_vec(),
        }
    }
}

/// One configured link kind.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct LinkKind {
    /// Kind name, matched against an edge's `kind`.
    pub name: String,
    /// Most edges of this kind one task may carry. Absent means no limit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<u32>,
    /// Note requirement for edges of this kind.
    pub note: NoteRule,
    /// Whether an unfinished target keeps the task from being ready and drives
    /// toposort and the `blocks` rank. Applies only when `validate` is
    /// `local-task-path`, because only a task can stay unfinished.
    pub blocking: bool,
    /// Whether edges of this kind must not form a cycle. Applies only when
    /// `validate` is `local-task-path`, because only edges between tasks can
    /// form one.
    pub acyclic: bool,
    /// Binds this kind to engine behavior. `hierarchy` makes it the parent
    /// relation behind `children`, `progress` and the close guard.
    /// `recurrence` makes it the edge `mt recur` walks and writes. A role
    /// applies only when `validate` is `local-task-path`, and at most one kind
    /// may hold each role.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<LinkRole>,
    /// The kind of thing this kind's targets are. The default,
    /// `local-task-path`, is a path from the linking task's file to another
    /// task's file. Any other value makes the targets something outside the
    /// backlog, such as a commit, a pull request or a build.
    pub validate: TargetValidator,
    /// Regex a target must match when `validate = "regex"`. That validator
    /// requires it, and every other validator rejects it. A missing or invalid
    /// pattern is a config error.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub regex: Option<String>,
}

impl LinkKind {
    /// The runtime rule this kind carries.
    fn rule(&self) -> KindRule {
        KindRule {
            max: self.max,
            note: self.note,
            blocking: self.blocking,
            acyclic: self.acyclic,
        }
    }
}

impl Default for LinkKind {
    fn default() -> Self {
        Self {
            name: String::new(),
            max: None,
            note: NoteRule::Optional,
            blocking: false,
            acyclic: false,
            role: None,
            validate: TargetValidator::LocalTaskPath,
            regex: None,
        }
    }
}

/// Note requirement for an edge kind.
#[derive(
    Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum NoteRule {
    /// A non-empty note is mandatory, as on the default `related` kind.
    Required,
    /// A note may appear but need not (the default).
    #[default]
    Optional,
    /// The kind rejects a note.
    Forbidden,
}
