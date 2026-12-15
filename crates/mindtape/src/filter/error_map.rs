//! Mapping a Typst query diagnostic into the filter language's own error
//! shapes and hint. Split out of `record.rs` for the file-size gate.

use crate::config::Config;
use crate::filter::FilterError;

/// The name in a Typst `unknown variable: <name>` diagnostic.
pub(crate) fn unknown_variable(message: &str) -> Option<&str> {
    message.strip_prefix("unknown variable: ").map(str::trim)
}

/// Map a compile error's bare `x-` name to the language's own undeclared
/// refusal, and a cut core field to its approved name and replacement hint. A
/// stored expression builds its problem in [`crate::filter::problems`].
pub(crate) fn public_error(err: FilterError, config: &Config) -> FilterError {
    if let FilterError::Expr(ref diagnostic) = err
        && let Some(name) = unknown_variable(&diagnostic.message)
    {
        if name == "role" || crate::filter::removed_field_hint(name).is_some() {
            return FilterError::UnknownField(name.to_owned());
        }
        if name.starts_with("x-") && !config.tasks.declares(name) {
            return FilterError::UndeclaredXField {
                name: name.to_owned(),
                root: crate::model::fields::root_of(name).to_owned(),
            };
        }
    }
    err
}

/// Give a Typst unknown-name diagnostic the nearest binding as its hint. The
/// binding list is the one [`crate::filter::vocabulary()`] reads.
pub(crate) fn enrich_compile_error(err: &mut crate::expr::ExprError, config: &Config) {
    if err.hint.is_some() {
        return;
    }
    let Some(name) = unknown_variable(&err.message) else {
        return;
    };
    let names = super::vocabulary::expression_names(config);
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    if let Some(near) = crate::suggest::nearest_owned(name, &refs) {
        err.hint = Some(format!("did you mean {near}?"));
    }
}
