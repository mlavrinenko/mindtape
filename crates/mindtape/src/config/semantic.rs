//! `Config::validate`: the semantic checks that go beyond TOML shape, run
//! over a parsed config and every layer merged into it.

use crate::config::Config;
use crate::config::dicts::validate_dicts;
use crate::config::ls::validate_ls_rules_with;
use crate::config::ls_columns::validate_ls_columns;
use crate::config::views::{validate_view_statuses, validate_views_with};
use crate::problem::Problem;
use crate::suggest::Unknown;

/// String problems as [`Problem`]s with nothing to suggest.
fn plain(problems: Vec<String>) -> impl Iterator<Item = Problem> {
    problems.into_iter().map(Problem::from)
}

impl Config {
    /// Run semantic checks that go beyond TOML shape (numeric scale and
    /// classification coverage). Returns the problems joined one per line.
    ///
    /// # Errors
    /// Returns the collected problems when the numeric fields are inconsistent.
    pub fn validate(&self) -> Result<(), Problem> {
        let mut problems: Vec<Problem> = plain(self.tasks.priority.validate("priority")).collect();
        problems.extend(plain(self.tasks.difficulty.validate("difficulty")));
        problems.extend(self.tasks.status.transition_problems());
        problems.extend(plain(crate::loader::derive::validate_root_globs(self)));
        for spec in &self.ls.default_sort {
            if let Err(msg) = crate::sort::validate_sort_spec_with(spec, self) {
                problems.push(msg.under("ls.default-sort"));
            }
        }
        problems.extend(validate_ls_columns(&self.ls, &self.tasks.fields));
        problems.extend(validate_views_with(&self.views, self));
        problems.extend(validate_view_statuses(&self.views, &self.tasks.status));
        problems.extend(validate_dicts(&self.dicts));
        problems.extend(crate::config::field_names::validate_field_names(
            &self.tasks,
        ));
        problems.extend(retired_problems(&self.tasks));
        problems.extend(crate::config::collect::validate_collectors(self));
        problems.extend(unknown_derived_refs(self));
        problems.extend(undeclared_extra_refs(self));
        problems.extend(unknown_extra_paths(self));
        problems.extend(crate::config::required::validate_requirements(self));
        problems.extend(crate::config::required::validate_values_when(self));
        problems.extend(plain(crate::config::links_validate::validate_link_kinds(
            self,
        )));
        problems.extend(crate::rules::validate_rules(self));
        problems.extend(plain(crate::rules::validate_rule_names(self)));
        problems.extend(crate::config::commits::validate_commits(self));
        problems.extend(plain(crate::body::headers::validate_header_rules(self)));
        problems.extend(plain(crate::body::content::validate_content_rules(self)));
        problems.extend(plain(crate::config::comments::validate_comments(self)));
        problems.extend(crate::config::actors::validate_actors(self));
        problems.extend(crate::config::add::validate_add(&self.add));
        problems.extend(crate::config::hooks::validate_flip_hooks(self));
        problems.extend(crate::config::hooks::validate_rm_hooks(self));
        // Two entries sharing a name can only come from one file: the merge
        // replaced any pair from different sources.
        problems.extend(hook_names(&self.on.flip, "on.flip"));
        problems.extend(plain(crate::body::headers::duplicate_rule_names(
            self.on.add.iter().map(|hook| hook.name.as_deref()),
            "on.add",
        )));
        problems.extend(hook_names(&self.on.rm, "on.rm"));
        problems.extend(plain(crate::waits::validate_checkers(self)));
        problems.extend(crate::estimate_queries::validate_config(self));
        problems.extend(validate_ls_rules_with(&self.ls.rules, self, &self.views));
        if let Some(status) = &self.retire.status
            && !self.tasks.status.contains(status)
        {
            problems.push(format!("retire.status: unknown status `{status}`").into());
        }
        if let Some(name) = &self.ls.default_view
            && !self.views.contains_key(name)
        {
            problems.push(
                Problem::new(format!("ls.default-view: unknown view `{name}`"))
                    .with(Unknown::among(name, self.views.keys().map(String::as_str))),
            );
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(Problem::join(problems))
        }
    }
}

/// Every `[tasks.retired] fields` entry a project cannot retire: a core field
/// the task marker still carries, or an `x-<ns>` name `[tasks.fields]` declares.
fn retired_problems(tasks: &crate::config::TasksConfig) -> Vec<Problem> {
    tasks
        .retired
        .fields
        .iter()
        .enumerate()
        .filter_map(|(index, name)| {
            let path = format!("tasks.retired.fields[{index}]");
            if crate::model::CORE_FIELDS.contains(&name.as_str()) {
                Some(Problem::new(format!("{path}: `{name}` is a core field")))
            } else if tasks.fields.contains_key(name) {
                Some(Problem::new(format!(
                    "{path}: `{name}` is declared in [tasks.fields]"
                )))
            } else {
                None
            }
        })
        .collect()
}

/// The duplicate-name problems of one hook array.
fn hook_names<H: crate::config::hooks::HookFields>(hooks: &[H], section: &str) -> Vec<Problem> {
    plain(crate::body::headers::duplicate_rule_names(
        hooks.iter().map(|hook| hook.parts().0),
        section,
    ))
    .collect()
}

/// Each stored filter's first problem from `check`, one per expression, each
/// prefixed by the dotted TOML path of the filter it is about.
fn stored_filter_problems(
    config: &Config,
    check: impl Fn(&str, &Config) -> Option<Problem>,
) -> Vec<Problem> {
    crate::config::warnings::filters(config)
        .into_iter()
        .filter_map(|(at, source)| check(&source, config).map(|problem| problem.under(&at)))
        .collect()
}

/// The first `x-<ns>` name each stored filter reads that `[tasks.fields]` does
/// not declare, one problem per expression. Every stored position fails load,
/// not only the ones [`crate::filter::expr_problem`] dry-runs: `has(x-team)`
/// reads a field without comparing it.
fn undeclared_extra_refs(config: &Config) -> Vec<Problem> {
    stored_filter_problems(config, crate::filter::undeclared_extra)
}

/// The first `x-<ns>` path each stored filter reads that the type
/// `[tasks.fields]` declares for its root does not carry, one problem per
/// expression. It reads [`crate::config::warnings::filters`], the one set the
/// warning channel reads too.
fn unknown_extra_paths(config: &Config) -> Vec<Problem> {
    stored_filter_problems(config, crate::filter::unknown_extra_path)
}

/// The first undeclared `derived.<name>` each stored filter reads, one problem
/// per expression. It reads [`crate::config::warnings::filters`], the one set
/// the warning channel reads too. A filter in any stored position fails here,
/// and a new position reaches this check and the warning channel at once.
fn unknown_derived_refs(config: &Config) -> Vec<Problem> {
    stored_filter_problems(config, crate::filter::unknown_derived)
}
