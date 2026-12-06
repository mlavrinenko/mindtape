//! [`active_rules`]: every rule a loaded config applies, one [`ActiveRule`]
//! each.
//!
//! It reads the typed [`Config`], whose rule arrays already hold what
//! [`crate::config::packs`] left after packs, same-name overrides and
//! `disable`. The listing then doesn't need a merge of its own. The
//! `[[on.flip]]` and `[[on.rm]]` pre-write actions that gate a write or carry a
//! `message` join them, since a gate refuses the way a rule does. An
//! after-the-write action cannot refuse, so it is no rule and stays out.

use serde::{Serialize, Serializer};

use crate::body::BODY_RULE_SEVERITY;
use crate::body::headers::rule_label;
use crate::config::Config;
use crate::config::commits::CommitRuleSpec;
use crate::config::hooks::{FlipAction, HookFields};
use crate::filter::Filter;
use crate::rules::{CheckSpec, RuleSpec};
use crate::validate::severity::Severity;

/// The config array a rule comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleSection {
    /// `[[tasks.rules]]`.
    TasksRules,
    /// `[[tasks.body.headers.rules]]`.
    BodyHeaders,
    /// `[[tasks.body.content.rules]]`.
    BodyContent,
    /// `[[commits.rules]]`.
    CommitsRules,
    /// `[[on.flip]]`, one entry per action.
    OnFlip,
    /// `[[on.rm]]`, one entry per action.
    OnRm,
}

impl RuleSection {
    /// The section's dotted TOML path, which leads each of its rule names.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::TasksRules => "tasks.rules",
            Self::BodyHeaders => "tasks.body.headers.rules",
            Self::BodyContent => "tasks.body.content.rules",
            Self::CommitsRules => "commits.rules",
            Self::OnFlip => "on.flip",
            Self::OnRm => "on.rm",
        }
    }
}

impl Serialize for RuleSection {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.path())
    }
}

/// One rule as the engine applies it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct ActiveRule {
    /// The array the rule comes from.
    #[schemars(with = "String")]
    pub section: RuleSection,
    /// The dotted name `mt config show --origin` prints, such as
    /// `tasks.rules.start-title-with-verb` or `tasks.rules[3]` for an unnamed
    /// rule. A hook action takes its hook's, followed by its slot, so it
    /// reads `on.flip.review-stale-task-before-starting.actions[1]`, or
    /// `on.flip[0].actions[1]` for an unnamed hook.
    pub name: String,
    /// The severity a breach reports at: the rule's own, else the level the
    /// engine applies to its section.
    pub severity: Severity,
    /// The fixed text a breach prints: the rule's `message`, else for an
    /// `assert` rule the engine's `must satisfy` advice. `None` when each
    /// breach words its own. A `check` rule prints what its function returns,
    /// and a body rule with no `message` prints its gate's text for the heading
    /// at fault. A hook gate with none leaves the advice to `mt flip` or
    /// `mt rm`.
    pub message: Option<String>,
    /// The filter gating which tasks, commits or writes the rule applies to.
    pub when: Option<String>,
    /// The `assert` expression of a `[[tasks.rules]]` or `[[commits.rules]]`
    /// entry.
    #[serde(rename = "assert")]
    pub assertion: Option<String>,
    /// The Typst function a `check` rule calls.
    pub check: Option<CheckSpec>,
    /// The command a hook action runs, as its config spells it. `None` for a
    /// rule that runs nothing, and for a gate that refuses on its `when`
    /// alone.
    pub run: Option<String>,
}

/// One derived field a project declares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct DerivedField {
    /// The field's name, `derived.<name>`.
    pub name: String,
    /// The query kind, `regex`, `typst`, `ast-grep` or `formula`.
    pub kind: String,
    /// A Typst query's module and function, `module::function`, an ast-grep
    /// query's language, pattern and optional glob, such as
    /// ``rust `parse_task($$$ARGS)` ``, or a formula query's expression and
    /// the record it reads.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// The declared `returns` type.
    pub returns: String,
    /// The layer or pack that declared the collector.
    pub origin: String,
    /// The `[[tasks.rules]]` entries that read the field, by report label.
    pub readers: Vec<String>,
}

/// Every derived field `config` declares, in declaration order, with the
/// rules that read it.
#[must_use]
pub fn active_derived(config: &Config) -> Vec<DerivedField> {
    let origins = config.collector_origins();
    config
        .tasks
        .collectors
        .iter()
        .enumerate()
        .map(|(index, spec)| {
            let name = format!("derived.{}", spec.name);
            DerivedField {
                readers: readers_of(config, &name),
                name,
                kind: spec.query.kind().to_owned(),
                detail: match &spec.query {
                    crate::config::CollectorQuery::Typst(query) => {
                        Some(format!("{}::{}", query.typst, query.function))
                    }
                    crate::config::CollectorQuery::AstGrep(query) => {
                        let ast = &query.ast_grep;
                        Some(match &ast.glob {
                            Some(glob) => {
                                format!("{} `{}` in `{glob}`", ast.language, ast.pattern)
                            }
                            None => format!("{} `{}`", ast.language, ast.pattern),
                        })
                    }
                    crate::config::CollectorQuery::Formula(query) => {
                        Some(format!("`{}` over `{}`", query.formula, query.field))
                    }
                    crate::config::CollectorQuery::Regex(_) => None,
                },
                returns: spec.returns.describe(),
                origin: origins
                    .get(index)
                    .map_or_else(|| "config".to_owned(), |entry| entry.origin.to_string()),
            }
        })
        .collect()
}

/// The labels of the `[[tasks.rules]]` entries whose `assert` or `when` reads
/// `name`, directly or through one of its record fields.
fn readers_of(config: &Config, name: &str) -> Vec<String> {
    let reads = |source: &Option<String>| {
        source
            .as_deref()
            .and_then(|source| Filter::parse(source).ok())
            .is_some_and(|filter| {
                filter.names().iter().any(|read| {
                    read == name
                        || read
                            .strip_prefix(name)
                            .is_some_and(|rest| rest.starts_with('.'))
                })
            })
    };
    config
        .tasks
        .rules
        .iter()
        .enumerate()
        .filter(|(_, rule)| reads(&rule.assertion) || reads(&rule.when))
        .map(|(index, rule)| rule.label(index))
        .collect()
}

/// Every rule `config` applies, in the order `mt config show --origin` lists
/// them: `[[tasks.rules]]`, the header and content body rules and
/// `[[commits.rules]]`, then each `[[on.flip]]` and `[[on.rm]]` action that
/// gates a write or carries a `message`.
#[must_use]
pub fn active_rules(config: &Config) -> Vec<ActiveRule> {
    let mut out: Vec<ActiveRule> = config
        .tasks
        .rules
        .iter()
        .enumerate()
        .map(|(index, rule)| task_rule(index, rule))
        .collect();
    let body = &config.tasks.body;
    let headers = body.headers.rules.iter();
    let content = body.content.rules.iter();
    let arrays: [(RuleSection, Vec<BodyParts<'_>>); 2] = [
        (
            RuleSection::BodyHeaders,
            headers
                .map(|r| (r.name.as_deref(), &r.message, &r.when))
                .collect(),
        ),
        (
            RuleSection::BodyContent,
            content
                .map(|r| (r.name.as_deref(), &r.message, &r.when))
                .collect(),
        ),
    ];
    for (section, rules) in arrays {
        out.extend(
            rules
                .into_iter()
                .enumerate()
                .map(|(index, parts)| body_rule(section, index, parts)),
        );
    }
    out.extend(
        config
            .commits
            .rules
            .iter()
            .enumerate()
            .map(|(index, rule)| commit_rule(index, rule)),
    );
    out.extend(hook_actions(
        RuleSection::OnFlip,
        config.on.flip.iter().map(HookFields::parts),
    ));
    out.extend(hook_actions(
        RuleSection::OnRm,
        config.on.rm.iter().map(HookFields::parts),
    ));
    out
}

/// One `[[commits.rules]]` entry.
fn commit_rule(index: usize, rule: &CommitRuleSpec) -> ActiveRule {
    ActiveRule {
        section: RuleSection::CommitsRules,
        name: rule_label(
            rule.name.as_deref(),
            RuleSection::CommitsRules.path(),
            index,
        ),
        severity: rule.severity,
        message: Some(rule.advice()),
        when: rule.when.clone(),
        assertion: Some(rule.assertion.clone()),
        check: None,
        run: None,
    }
}

/// One `[[tasks.rules]]` entry. A `check` rule prints what its function
/// returns and ignores `message`, so it lists none.
fn task_rule(index: usize, rule: &RuleSpec) -> ActiveRule {
    ActiveRule {
        section: RuleSection::TasksRules,
        name: rule_label(rule.name.as_deref(), RuleSection::TasksRules.path(), index),
        severity: rule.severity,
        message: rule.check.is_none().then(|| rule.advice()),
        when: rule.when.clone(),
        assertion: rule.assertion.clone(),
        check: rule.check.clone(),
        run: None,
    }
}

/// A body rule's `name`, `message` and `when`.
type BodyParts<'a> = (Option<&'a str>, &'a Option<String>, &'a Option<String>);

/// One header or content body rule, at the severity both gates report.
fn body_rule(section: RuleSection, index: usize, parts: BodyParts<'_>) -> ActiveRule {
    let (name, message, when) = parts;
    ActiveRule {
        section,
        name: rule_label(name, section.path(), index),
        severity: BODY_RULE_SEVERITY,
        message: message.clone(),
        when: when.clone(),
        assertion: None,
        check: None,
        run: None,
    }
}

/// Each action of `hooks` that gates a write or carries a `message`, under
/// `section`. A gate refuses even with no message. `mt flip` and `mt rm` refuse
/// on it and only warn on a plain `run` (`cmd/flip/hooks.rs` and
/// `cmd/rm/mod.rs` in the CLI), so a gate is an error and a `run` a warning.
fn hook_actions<'a>(
    section: RuleSection,
    hooks: impl Iterator<Item = (Option<&'a str>, &'a str, &'a [FlipAction])>,
) -> Vec<ActiveRule> {
    let mut out = Vec::new();
    for (index, (name, when, actions)) in hooks.enumerate() {
        let when = Some(when.to_owned()).filter(|when| !when.is_empty());
        for (slot, action) in actions
            .iter()
            .enumerate()
            .filter(|(_, action)| action.gate || action.message.is_some())
        {
            out.push(ActiveRule {
                section,
                name: format!(
                    "{}.actions[{slot}]",
                    rule_label(name, section.path(), index)
                ),
                severity: hook_severity(action),
                message: action.message.clone(),
                when: when.clone(),
                assertion: None,
                check: None,
                run: action.run.as_ref().map(ToString::to_string),
            });
        }
    }
    out
}

const fn hook_severity(action: &FlipAction) -> Severity {
    if action.gate {
        Severity::Error
    } else {
        Severity::Warn
    }
}

#[cfg(test)]
#[path = "active_rules_tests.rs"]
mod tests;
