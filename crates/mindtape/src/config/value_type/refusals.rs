//! The refusals the walk draws. Each one carries the JSON pointer it is about.
//! A keyword outside the subset earns one, and so does a `$schema` of another
//! dialect. A `type` or a `format` that `mt` has no atom for earns one too. So
//! does a structural keyword on a shape that doesn't read it.

use serde_json::{Map, Value};

use super::constraints::RESOLVED_ENUM;
use super::parse::structural;
use crate::config::schema_subset::{ALLOWED, refusal};
use crate::problem::Problem;

/// The one dialect a `type` may name in `$schema`: the subset follows it, and
/// the validator compiles it.
const DRAFT: &str = "https://json-schema.org/draft/2020-12/schema";

/// Refuse a structural keyword that does not apply to a shape of `kind`, which
/// `reads` lists the keywords of. Without this, `properties` on an array would
/// vanish from `describe` and `to_schema` without a word.
pub(super) fn refuse_inapplicable(
    entries: &Map<String, Value>,
    kind: &str,
    reads: &[&str],
    at: &str,
) -> Result<(), Problem> {
    for keyword in ALLOWED {
        if structural(keyword) && !reads.contains(&keyword) && entries.contains_key(keyword) {
            return Err(Problem::new(format!(
                "{at}/{keyword}: `{keyword}` on {kind} is not supported yet"
            )));
        }
    }
    Ok(())
}

/// The refusal of a `type` that is neither a name nor an array of names.
pub(super) fn names_refusal(at: &str, keyword: &str) -> Problem {
    Problem::new(format!("{at}/{keyword}: `{keyword}` is an array of names"))
}

/// The refusal of a `type` `Mindtape` has no atom for.
pub(super) fn unknown_type(name: &str, at: &str) -> Problem {
    let hint = match name {
        "bool" => "write `boolean`",
        "int" => "write `integer`",
        _ => "use one of null, boolean, integer, number, string, array or object",
    };
    Problem::new(format!(
        "{at}/type: {} is not a type",
        crate::config::quote(name)
    ))
    .hint(hint)
}

/// The refusal of `path` or `date` written as a `type` name, which is a
/// bare-string shorthand only.
pub(super) fn shorthand_only(name: &str, at: &str) -> Problem {
    Problem::new(format!("{at}/type: `{name}` is a shorthand")).hint(format!(
        "write `type = \"string\"` and `format = \"{name}\"`"
    ))
}

/// The refusal of a `type` array that spells no name.
pub(super) fn no_type(at: &str) -> Problem {
    Problem::new(format!("{at}/type: `type` names no shape"))
        .hint("write `type = \"string\"` or another shape")
}

/// The refusal of a `type` that is `null` alone, which `mt` has no shape for.
pub(super) fn only_null(at: &str) -> Problem {
    Problem::new(format!("{at}/type: `null` alone is not supported yet"))
}

/// The refusal of a union of shapes, which `mt` has no shape for.
pub(super) fn union_of_shapes(at: &str) -> Problem {
    Problem::new(format!("{at}/type: a union of shapes is not supported yet"))
}

/// The refusal of a `format` `Mindtape` has no atom for, naming the formats it
/// reads so a typo has somewhere to go.
pub(super) fn unknown_format(format: &str, at: &str) -> Problem {
    Problem::new(format!("{at}/format: `{format}` is not supported yet"))
        .hint("use one of `path`, `date` or `date-time`")
}

/// Refuse every keyword outside the subset, naming the pointer and the keyword,
/// and draw the workaround the subset holds for it.
///
/// `propertyNames` holds a schema the walk doesn't read. The gate reads it here
/// all the same. Every other schema-valued keyword reaches this function
/// through [`walk`](super::parse::walk).
pub(super) fn refuse_unknown(entries: &Map<String, Value>, at: &str) -> Result<(), Problem> {
    for (keyword, value) in entries {
        if keyword != RESOLVED_ENUM && !ALLOWED.contains(&keyword.as_str()) {
            return Err(refusal(keyword, &format!("{at}/{keyword}")));
        }
        if keyword == "propertyNames"
            && let Value::Object(nested) = value
        {
            refuse_unknown(nested, &format!("{at}/{keyword}"))?;
        }
    }
    Ok(())
}

/// Refuse a `$schema` other than the one the subset follows, before the
/// validator reads it. A `$schema` rides along as an annotation, and the
/// validator would compile the dialect it points at, or draw its own message
/// for a URL it cannot reach.
pub(super) fn refuse_schema(entries: &Map<String, Value>, at: &str) -> Result<(), Problem> {
    let Some(value) = entries.get("$schema") else {
        return Ok(());
    };
    let key = format!("{at}/$schema");
    let Some(uri) = value.as_str() else {
        return Err(Problem::new(format!(
            "{key}: `$schema` is a URI, not {}",
            crate::config::quote(&value.to_string())
        ))
        .hint(format!("write `$schema = \"{DRAFT}\"`")));
    };
    if uri == DRAFT {
        return Ok(());
    }
    let named =
        match uri {
            "http://json-schema.org/draft-07/schema#"
            | "http://json-schema.org/draft-07/schema" => "draft-07".to_owned(),
            "https://json-schema.org/draft/2019-09/schema"
            | "http://json-schema.org/draft/2019-09/schema" => "draft 2019-09".to_owned(),
            "http://json-schema.org/draft-06/schema#"
            | "http://json-schema.org/draft-06/schema" => "draft-06".to_owned(),
            "http://json-schema.org/draft-04/schema#"
            | "http://json-schema.org/draft-04/schema" => "draft-04".to_owned(),
            other => crate::config::quote(other),
        };
    Err(Problem::new(format!(
        "{key}: `$schema` names {named}, which is not supported yet"
    )))
}
