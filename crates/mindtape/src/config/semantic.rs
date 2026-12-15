//! `Config::validate`: the semantic checks that go beyond TOML shape, run
//! over a parsed config and every layer merged into it.

use crate::config::Config;
use crate::config::dicts::validate_dicts;
use crate::config::ls::validate_ls_rules_with;
use crate::config::ls_columns::validate_ls_columns;
use crate::config::views::validate_views_with;
use crate::problem::Problem;
use crate::suggest::Unknown;

/// String problems as [`Problem`]s with nothing to suggest.
fn plain(problems: Vec<String>) -> impl Iterator<Item = Problem> {
    problems.into_iter().map(Problem::from)
}

impl Config {
    /// Run semantic checks that go beyond TOML shape (the status legend's
    /// transitions, the column and view vocabularies, the declared fields).
    /// Returns the problems joined one per line.
    ///
    /// # Errors
    /// Returns the collected problems when the config is inconsistent.
    pub fn validate(&self) -> Result<(), Problem> {
        let mut problems: Vec<Problem> = Vec::new();
        problems.extend(self.tasks.status.transition_problems());
        problems.extend(plain(crate::loader::derive::validate_root_globs(self)));
        for spec in &self.ls.default_sort {
            if let Err(msg) = crate::sort::validate_sort_spec_with(spec, self) {
                problems.push(msg.under("ls.default-sort"));
            }
        }
        problems.extend(validate_ls_columns(&self.ls, &self.tasks));
        problems.extend(validate_views_with(&self.views, self));
        problems.extend(validate_dicts(&self.dicts));
        problems.extend(crate::config::field_names::validate_field_names(self));
        problems.extend(retired_problems(&self.tasks));
        problems.extend(crate::config::collect::validate_collectors(self));
        if let Some(source) = &self.rm.default_filter {
            let probe = crate::filter::probe_task(self);
            if let Some(problem) = crate::filter::expr_problem_in_set(source, &probe, self) {
                problems.push(problem.under("rm.default-filter"));
            }
        }
        problems.extend(crate::config::required::validate_requirements(self));
        problems.extend(crate::config::required::validate_values_when(self));
        problems.extend(crate::config::display::validate_display(self));
        problems.extend(plain(crate::config::links_validate::validate_link_kinds(
            self,
        )));
        problems.extend(crate::rules::validate_rules(self));
        problems.extend(plain(crate::rules::validate_rule_names(self)));
        problems.extend(crate::config::commits::validate_commits(self));
        problems.extend(crate::body::headers::validate_header_rules(self));
        problems.extend(crate::body::content::validate_content_rules(self));
        problems.extend(plain(crate::config::comments::validate_comments(self)));
        problems.extend(crate::config::add::validate_add(&self.add));
        problems.extend(plain(crate::recur::check_config(&self.tasks.recur)));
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
