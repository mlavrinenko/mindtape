//! Load-time warnings: what a config stores that loads fine but is likely a
//! mistake. [`Config::validate`](crate::config::Config::validate) refuses what
//! cannot work, and this module only reports. A command still runs.
//!
//! Today that is a stored filter that references an `x-` field `[tasks.fields]`
//! does not declare, beside fields it does. Reading an undeclared name is
//! legal, so the misspelling `x-machnie` matches no task and passes silently.

use crate::config::Config;
use crate::problem::Problem;

/// Every warning for `config`, each prefixed by the dotted TOML path of the
/// filter it is about.
pub(crate) fn warnings(config: &Config) -> Vec<Problem> {
    filters(config)
        .into_iter()
        .flat_map(|(path, source)| {
            crate::filter::undeclared_extras(&source, config)
                .into_iter()
                .map(move |problem| problem.under(&path))
        })
        .collect()
}

/// Every stored filter in `config` with its dotted TOML path. The warning
/// channel and [`crate::config::Config::validate`]'s hard checks both read this
/// one set. A new stored position reaches every reader at once.
pub(crate) fn filters(config: &Config) -> Vec<(String, String)> {
    let mut out = crate::config::required::field_filters(config);
    out.extend(task_rule_filters(config));
    out.extend(body_rule_filters(config));
    out.extend(view_filters(config));
    out.extend(ls_rule_filters(config));
    out.extend(hook_filters(config));
    out.extend(
        config
            .rm
            .default_filter
            .iter()
            .map(|filter| ("rm.default-filter".to_owned(), filter.clone())),
    );
    out
}

/// `rules` as `(path, expression)` pairs, keeping only the entries that store
/// one. `array` is the dotted TOML path of the array and `leaf` the key that
/// holds the expression.
fn stored<'a>(
    array: &str,
    leaf: &str,
    rules: impl Iterator<Item = &'a Option<String>>,
) -> Vec<(String, String)> {
    rules
        .enumerate()
        .filter_map(|(index, expression)| {
            expression
                .as_ref()
                .map(|expression| (format!("{array}[{index}].{leaf}"), expression.clone()))
        })
        .collect()
}

/// The `assert` and `when` of every `[[tasks.rules]]` entry.
fn task_rule_filters(config: &Config) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (index, spec) in config.tasks.rules.iter().enumerate() {
        let path = format!("tasks.rules[{index}]");
        out.extend(
            spec.assertion
                .iter()
                .map(|expr| (format!("{path}.assert"), expr.clone())),
        );
        out.extend(
            spec.when
                .iter()
                .map(|expr| (format!("{path}.when"), expr.clone())),
        );
    }
    out
}

/// The `when` of every `[[tasks.body.headers.rules]]` and
/// `[[tasks.body.content.rules]]` entry.
fn body_rule_filters(config: &Config) -> Vec<(String, String)> {
    let headers = stored(
        "tasks.body.headers.rules",
        "when",
        config
            .tasks
            .body
            .headers
            .rules
            .iter()
            .map(|rule| &rule.when),
    );
    let content = stored(
        "tasks.body.content.rules",
        "when",
        config
            .tasks
            .body
            .content
            .rules
            .iter()
            .map(|rule| &rule.when),
    );
    headers.into_iter().chain(content).collect()
}

/// The `filter` of every `[views.<name>]` entry.
fn view_filters(config: &Config) -> Vec<(String, String)> {
    config
        .views
        .iter()
        .map(|(name, view)| (format!("views.{name}.filter"), view.filter.clone()))
        .collect()
}

/// The `filter` of every `[[ls.rules]]` entry that stores one.
fn ls_rule_filters(config: &Config) -> Vec<(String, String)> {
    stored(
        "ls.rules",
        "filter",
        config.ls.rules.iter().map(|rule| &rule.filter),
    )
}

/// The `when` of every `[[on.flip]]` and `[[on.rm]]` entry, the flip hook
/// desugared.
fn hook_filters(config: &Config) -> Vec<(String, String)> {
    let flip = config.on.flip.iter().enumerate().map(|(index, hook)| {
        (
            format!("on.flip[{index}].when"),
            crate::config::hooks::desugar_into(&hook.when, ""),
        )
    });
    let rm = config
        .on
        .rm
        .iter()
        .enumerate()
        .map(|(index, hook)| (format!("on.rm[{index}].when"), hook.when.clone()));
    flip.chain(rm).collect()
}
