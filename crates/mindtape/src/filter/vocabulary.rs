//! The names a filter expression can read, from the one binding list the query
//! wrapper builds: [`crate::expr::bindings`]'s field names plus the prelude's
//! words and spelled functions.

use crate::config::Config;

/// The names the query prelude binds besides the record's fields: the filter
/// words and the spelled functions `changed`, `touches`, `stale` and
/// `count_paths`.
const PRELUDE_NAMES: [&str; 16] = [
    "ready",
    "blocked",
    "exists",
    "status_date",
    "status_note",
    "status_index",
    "tasks",
    "now",
    "date",
    "ago",
    "old",
    "in_view",
    "changed",
    "touches",
    "count_paths",
    "stale",
];

/// Every binding name a filter reads for `config`: the wrapper's field
/// bindings, the prelude's words and functions, dictionaries, views and the
/// legend's statuses. The one list `names_term`, compile hints and the docs
/// vocabulary read.
#[must_use]
pub fn vocabulary(config: &Config) -> Vec<String> {
    let mut names = expression_names(config);
    for entry in &config.tasks.status.entries {
        if !names.iter().any(|known| known == &entry.value) {
            names.push(entry.value.clone());
        }
    }
    names
}

/// The names an expression's compile hints and `names_term` read: the wrapper's
/// bindings, the prelude's words, dictionaries and views, without the legend's
/// status values.
pub(crate) fn expression_names(config: &Config) -> Vec<String> {
    let mut names: Vec<String> = crate::expr::binding_names(config);
    let mut add = |name: &str| {
        if !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    };
    for name in crate::expr::derived_keys(config) {
        add(&format!("derived.{name}"));
    }
    for name in PRELUDE_NAMES {
        add(name);
    }
    for name in config.dicts.keys() {
        add(name);
    }
    for name in config.views.keys() {
        add(name);
    }
    names
}

/// The filter vocabulary for the docs: the default config's binding list plus
/// the prelude's names, read from the one list the load-time diagnostics use.
#[must_use]
pub fn vocabulary_names() -> Vec<String> {
    vocabulary(&Config::default())
}

/// [`vocabulary_names`] beside whether each name is a field binding, a bare
/// value the prelude binds, or a prelude function. The docs dump uses the kind
/// so a field never prints with function arity and a bare boolean value never
/// prints as a call.
#[must_use]
pub fn vocabulary_entries() -> Vec<(String, &'static str)> {
    let config = Config::default();
    let fields: std::collections::BTreeSet<String> =
        crate::expr::binding_names(&config).into_iter().collect();
    vocabulary(&config)
        .into_iter()
        .map(|name| {
            let kind = if fields.contains(&name)
                || matches!(
                    name.as_str(),
                    "tasks" | "status_date" | "status_note" | "status_index"
                ) {
                "field"
            } else if matches!(name.as_str(), "ready" | "blocked" | "exists") {
                "value"
            } else {
                "function"
            };
            (name, kind)
        })
        .collect()
}
