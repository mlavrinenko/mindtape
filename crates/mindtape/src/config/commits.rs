//! `[commits]` and `[[commits.rules]]`: what `mt check --commit-msg` holds a
//! commit to.
//!
//! ```toml
//! [commits]
//! trailer = "Refs"
//!
//! [[commits.rules]]
//! name    = "name-task-in-refs-trailer"
//! scope   = "commit"
//! when    = '!tasks_only'
//! assert  = 'has(refs)'
//! message = "name the task this commit works on: `Refs: <stem>`"
//! ```
//!
//! A rule has the `[[tasks.rules]]` shape (`name`, `when`, `assert`,
//! `message`, `severity`) over a [`CommitRecord`] instead of a task. Its
//! expressions use the language [`crate::commit::expr`] reads. A
//! `scope = "task"` rule runs once per task the commit changes or references,
//! reading it as of `HEAD`, the index and the working tree
//! ([`crate::commit::task_expr`]):
//!
//! ```toml
//! [[commits.rules]]
//! name    = "flip-task-with-its-work"
//! scope   = "task"
//! when    = 'into("wip") || into("done")'
//! assert  = 'named && !tasks_only'
//! message = "start or close a task in a commit that carries its work"
//! ```
//!
//! A `scope = "tip"` rule is the other end of a range. `mt check --commits`
//! runs it once per task any commit of the range references, over that task as
//! the range's newest commit holds it ([`crate::commit::tip`]). It is a plain
//! `[[tasks.rules]]` expression, since a tip has one task state and no commit
//! fields:
//!
//! ```toml
//! [[commits.rules]]
//! name    = "finish-named-task-at-tip"
//! scope   = "tip"
//! assert  = '!(status == "wip")'
//! message = "run `mt done <stem>` and commit it with the task's last work"
//! ```
//!
//! Rules merge by `name` across rule packs and layers exactly as
//! `[[tasks.rules]]` does ([`crate::config::packs`]). A project overrides a
//! built-in rule by redeclaring its name, or drops it with `disable`.
//!
//! Every expression is dry-run at config load ([`validate_commits`]). A rule
//! that references a task field is one config error rather than a hook that
//! fails every commit.

use serde::{Deserialize, Serialize};

use crate::commit::CommitRecord;
use crate::commit::expr::{CommitExpr, commit_expr_problem};
use crate::commit::task_expr::{TaskScope, desugar_commit_into, task_expr_problem};
use crate::commit::tasks::CommitStates;
use crate::config::Config;
use crate::filter::FilterError;

use crate::problem::Problem;
use crate::shell::ConfigCommand;
use crate::validate::severity::Severity;

/// How commits reference the tasks they work on, or the work they track
/// elsewhere, and the rules that check a commit.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct CommitsConfig {
    /// The trailer key whose values reference tasks by stem (`Refs: <stem>`) or
    /// external work matching `external-refs`. Matched case-insensitively. The
    /// command refuses a value that matches neither a task nor an external
    /// pattern.
    pub trailer: String,
    /// Regexes for trailer values that reference work outside the backlog, such
    /// as a tracker issue (`^r#[0-9]+$`). A value that references a task is a
    /// task ref. Otherwise a value that matches a pattern is an external ref,
    /// kept opaque. Otherwise the command refuses it. A value may hold more
    /// than one ref, split on commas or whitespace. A ref that holds either
    /// goes in double quotes or escapes it with a backslash.
    pub external_refs: Vec<String>,
    /// A command that checks each commit message. `mt check --commit-msg`
    /// and `mt check --commits` run it once per message, from the project
    /// root, with the message on stdin. A non-zero exit fails the check, and
    /// the check reports each line the command prints as one problem. Absent
    /// means no external message check.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<ConfigCommand>,
    /// Assertions every checked commit must satisfy.
    pub rules: Vec<CommitRuleSpec>,
}

impl Default for CommitsConfig {
    fn default() -> Self {
        Self {
            trailer: "Refs".to_owned(),
            external_refs: Vec::new(),
            run: None,
            rules: Vec::new(),
        }
    }
}

impl CommitsConfig {
    /// Whether any rule runs per task, which needs the commit's states loaded.
    #[must_use]
    pub fn has_task_rules(&self) -> bool {
        self.rules
            .iter()
            .any(|rule| rule.scope == CommitScope::Task)
    }
}

/// The input a commit rule reads.
#[derive(
    Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum CommitScope {
    /// Once per commit, over its `subject`, `refs`, `files`, `trailers`,
    /// `tasks_only`, `in_range` and `is_merge`.
    #[default]
    Commit,
    /// Once per task the commit changes or names, over the commit's fields
    /// plus `named` and the task as of `head(...)`, `staged(...)` and
    /// `worktree(...)`.
    Task,
    /// Once per task each checked commit of a range references, over the task
    /// as the range's newest commit holds it, in the filter language of
    /// `[[tasks.rules]]`. Only `mt check --commits` runs it. The check skips a
    /// task the tip lacks.
    Tip,
}

/// One assertion a checked commit must satisfy.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct CommitRuleSpec {
    /// The name a report shows for the rule (`commits.rules.<name>`). The same
    /// name overrides or `disable`s the rule across packs. Optional: an
    /// unnamed rule reports by its position (`commits.rules[0]`).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The input the rule reads. Default `commit`.
    #[serde(default)]
    pub scope: CommitScope,
    /// Commit expression that must hold for every commit the rule applies to.
    #[serde(rename = "assert")]
    #[schemars(extend("x-expression" = "commit"))]
    pub assertion: String,
    /// Commit expression gating which commits the rule applies to. Absent
    /// means every commit.
    #[serde(default)]
    #[schemars(extend("x-expression" = "commit"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// What a breach tells the author, in place of the default advice that
    /// quotes the `assert` expression.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Whether a breach fails the check or only reports. Default `error`.
    #[serde(default)]
    pub severity: Severity,
}

impl CommitRuleSpec {
    /// How this rule identifies itself in a report.
    #[must_use]
    pub fn label(&self, index: usize) -> String {
        match &self.name {
            Some(name) => format!("commits.rules.{name}"),
            None => format!("commits.rules[{index}]"),
        }
    }

    /// Whether the rule reads the working tree: `worktree(...)`, or
    /// `changed(...)`, whose git states are the checkout's own. A past commit
    /// has neither, and a range check skips the rule.
    #[must_use]
    pub fn reads_worktree(&self) -> bool {
        let rule = Rule::parse(self);
        [rule.when.as_ref(), Some(&rule.assertion)]
            .into_iter()
            .flatten()
            .filter_map(|expr| expr.as_ref().ok())
            .any(|expr| expr.calls("worktree") || expr.calls("changed"))
    }
}

impl CommitRuleSpec {
    /// The text a breach reports to the author: the rule's `message`, else
    /// `must satisfy` and the expression.
    pub(crate) fn advice(&self) -> String {
        self.message
            .clone()
            .unwrap_or_else(|| format!("must satisfy `{}`", self.assertion))
    }

    /// The breach this rule reports for `held`, the result of reading its
    /// assertion: none when it held, else the rule's message, or the failure
    /// when the assertion did not evaluate.
    pub(crate) fn breach(
        &self,
        index: usize,
        task: Option<&str>,
        held: Result<bool, String>,
    ) -> Option<CommitBreach> {
        let message = match held {
            Ok(true) => return None,
            Ok(false) => self.advice(),
            Err(err) => err,
        };
        Some(CommitBreach {
            label: self.label(index),
            task: task.map(ToOwned::to_owned),
            message,
            severity: self.severity,
        })
    }
}

/// One breached commit rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitBreach {
    /// The rule's label (`commits.rules.<name>`).
    pub label: String,
    /// The stem of the task a `scope = "task"` rule breached for.
    pub task: Option<String>,
    /// What to fix.
    pub message: String,
    /// Whether it fails the check.
    pub severity: Severity,
}

/// Evaluate every `[[commits.rules]]` entry over `commit`, in config order. A
/// `scope = "task"` rule runs once per task in [`CommitRecord::tasks`], reading
/// `states`. With no `states` the task rules do not run. With no working tree
/// among them, a rule that [reads it](CommitRuleSpec::reads_worktree) does not
/// run.
///
/// A `when` that fails to evaluate excludes the commit. An `assert` that fails
/// to evaluate is a breach that reports the failure, the same reading
/// `[[tasks.rules]]` takes. Load-time validation makes both unreachable for a
/// loaded config.
#[must_use]
pub fn check_commit(
    commit: &CommitRecord,
    states: Option<&CommitStates>,
    config: &Config,
) -> Vec<CommitBreach> {
    let mut breaches = Vec::new();
    let no_worktree = states.is_none_or(|states| states.worktree.is_none());
    for (index, spec) in config.commits.rules.iter().enumerate() {
        if no_worktree && spec.reads_worktree() {
            continue;
        }
        let rule = Rule::parse(spec);
        match spec.scope {
            CommitScope::Commit => {
                breaches.extend(rule.check(spec, index, None, |expr| expr.matches(commit, config)));
            }
            CommitScope::Task => {
                let Some(states) = states else { continue };
                for stem in &commit.tasks {
                    let scope = TaskScope::new(stem, states, config);
                    breaches.extend(rule.check(spec, index, Some(stem), |expr| {
                        expr.matches_task(commit, &scope)
                    }));
                }
            }
            CommitScope::Tip => {}
        }
    }
    breaches
}

/// One rule's parsed expressions, `into(...)` rewritten for a task rule.
struct Rule {
    when: Option<Result<CommitExpr, String>>,
    assertion: Result<CommitExpr, String>,
}

impl Rule {
    fn parse(spec: &CommitRuleSpec) -> Self {
        let source = |expr: &str| match spec.scope {
            CommitScope::Commit | CommitScope::Tip => expr.to_owned(),
            CommitScope::Task => desugar_commit_into(expr),
        };
        let parse = |expr: &str| CommitExpr::parse(&source(expr)).map_err(|err| err.to_string());
        Self {
            when: spec.when.as_deref().map(parse),
            assertion: parse(&spec.assertion),
        }
    }

    /// The breach `spec` reports when `eval` reads the rule as applying and
    /// its assertion as failing.
    fn check(
        &self,
        spec: &CommitRuleSpec,
        index: usize,
        task: Option<&str>,
        eval: impl Fn(&CommitExpr) -> Result<bool, FilterError>,
    ) -> Option<CommitBreach> {
        let run = |expr: &Result<CommitExpr, String>| match expr {
            Ok(expr) => eval(expr).map_err(|err| err.to_string()),
            Err(err) => Err(err.clone()),
        };
        if !self
            .when
            .as_ref()
            .is_none_or(|when| run(when).unwrap_or(false))
        {
            return None;
        }
        spec.breach(index, task, run(&self.assertion))
    }
}

/// Config-load checks for `[commits]`: a non-empty trailer key, every rule's
/// expressions dry-run, and no two rules sharing a name within one file. The
/// pack merge has already collapsed cross-source ones.
pub(crate) fn validate_commits(config: &Config) -> Vec<Problem> {
    let mut problems = Vec::new();
    if config.commits.trailer.trim().is_empty() {
        problems.push("commits.trailer: must name a trailer key".into());
    }
    if config
        .commits
        .run
        .as_ref()
        .is_some_and(ConfigCommand::is_blank)
    {
        problems.push("commits.run: must name a command".into());
    }
    for (index, pattern) in config.commits.external_refs.iter().enumerate() {
        if let Err(err) = regex::Regex::new(pattern) {
            problems.push(
                format!("commits.external-refs[{index}]: invalid regex `{pattern}`: {err}").into(),
            );
        }
    }
    for (index, spec) in config.commits.rules.iter().enumerate() {
        let path = format!("commits.rules[{index}]");
        for (key, source) in [
            ("assert", Some(&spec.assertion)),
            ("when", spec.when.as_ref()),
        ] {
            let Some(source) = source else { continue };
            let derived = crate::commit::expr::CommitExpr::parse(source)
                .ok()
                .is_some_and(|expr| expr.names().iter().any(|name| name.starts_with("derived.")));
            if derived {
                problems.push(
                    format!("{path}.{key}: `derived.` fields are not available to commit rules")
                        .into(),
                );
            }
        }
        let problem = |source: &str| match spec.scope {
            CommitScope::Commit => commit_expr_problem(source, config),
            CommitScope::Task => task_expr_problem(source, config),
            CommitScope::Tip => crate::filter::expr_problem_in_set(
                source,
                &crate::filter::probe_task(config),
                config,
            ),
        };
        if let Some(problem) = problem(&spec.assertion) {
            problems.push(problem.under(&format!("{path}.assert")));
        }
        if let Some(problem) = spec.when.as_deref().and_then(problem) {
            problems.push(problem.under(&format!("{path}.when")));
        }
    }
    problems.extend(
        crate::body::headers::duplicate_rule_names(
            config.commits.rules.iter().map(|rule| rule.name.as_deref()),
            "commits.rules",
        )
        .into_iter()
        .map(Problem::from),
    );
    problems
}

#[cfg(test)]
#[path = "commits_tests.rs"]
mod tests;
