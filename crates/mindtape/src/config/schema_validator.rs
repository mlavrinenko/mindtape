//! The compiled JSON Schema validator behind a field's `type` or a collector's
//! `returns`.
//!
//! [`compile`] builds the validator the `accepts` read answers with. It takes
//! the directory a `$ref` resolves against and percent-encodes it to a
//! `file://` URI. It then reads every `$ref` target itself, before the
//! validator compiles. `resolve-file` would otherwise read the file at compile
//! time, and the reads and the validator could disagree about which file they
//! saw. The bytes the pre-flight read parsed are the bytes the validator gets,
//! through a [`Registry`].
//!
//! Format assertion is on, because `validator_for` leaves it off and
//! `type = "date"` would then accept `"not-a-date"`.
//!
//! [`FieldValidators`] is the side table a config load fills: one compiled
//! validator per `[tasks.fields.<name>]`, keyed by field name.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use jsonschema::{Registry, Validator};
use serde_json::Value;

use crate::config::schema_subset;
use crate::config::tasks::FieldConfig;
use crate::problem::Problem;

/// A schema compiled once, ready to accept or refuse a value.
///
/// Opaque: `jsonschema` stays out of this crate's public API, and the type
/// carries no `PartialEq`, `Serialize` or `Deserialize`, so it lives in a side
/// table keyed by field name rather than inside [`crate::config::Config`].
#[derive(Debug, Clone)]
pub struct SchemaValidator(Validator);

impl SchemaValidator {
    /// Whether `value` satisfies the schema.
    #[must_use]
    pub fn accepts(&self, value: &Value) -> bool {
        self.0.is_valid(value)
    }
}

/// The compiled validator behind each `[tasks.fields.<name>] type`, keyed by
/// field name.
///
/// A side table, because [`SchemaValidator`] carries no `PartialEq`,
/// `Serialize` or `JsonSchema` and so cannot sit inside
/// [`crate::config::Config`]'s derives. [`FieldValidators::build`] fills it once
/// per config load, and [`crate::model::field_descriptor::Descriptor`] reads it
/// on every value.
#[derive(Debug, Clone, Default)]
pub(crate) struct FieldValidators(BTreeMap<String, SchemaValidator>);

impl FieldValidators {
    /// Compile the `type` of every field in `fields`. `base` answers the
    /// directory a `$ref` in that field's schema resolves against.
    ///
    /// # Errors
    /// Returns the first [`Problem`], led by the config key of the field it
    /// belongs to.
    pub(crate) fn build(
        fields: &BTreeMap<String, FieldConfig>,
        base: impl Fn(&str) -> PathBuf,
    ) -> Result<Self, Problem> {
        let mut out = BTreeMap::new();
        for (name, field) in fields {
            let mut schema = field.ty.ty().to_schema();
            // The field's own `enum` is the allowed set, which
            // `Descriptor::allowed` reads and refuses with a message naming the
            // nearest entry. A validator that also enforced it would answer
            // first, with the bare `type` refusal. A leaf's `enum` stays, since
            // no reader owns it.
            if let Value::Object(entries) = &mut schema {
                entries.remove("enum");
            }
            let validator = compile(&schema, &base(name))
                .map_err(|problem| problem.under(&format!("tasks.fields.{name}.type")))?;
            out.insert(name.clone(), validator);
        }
        Ok(Self(out))
    }

    /// The validator behind `name`'s `type`, or `None` when the config has no
    /// such field.
    pub(crate) fn get(&self, name: &str) -> Option<&SchemaValidator> {
        self.0.get(name)
    }
}

impl PartialEq for FieldValidators {
    /// Always equal, as [`crate::config::DictCache`] is. The table is a
    /// function of the `[tasks.fields]` section `Config` already compares, and
    /// of the directories the config loaded from, which `Config` equality
    /// never claims to draw.
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

/// Compile `schema` into a validator, with `base` the directory a `$ref`
/// resolves against.
///
/// # Errors
/// Returns a [`Problem`] naming the path of a `$ref` file that is missing or
/// doesn't hold JSON, or the JSON pointer of a schema the validator refuses.
pub fn compile(schema: &Value, base: &Path) -> Result<SchemaValidator, Problem> {
    let files = schema_subset::load_refs(schema, base)?;
    let mut builder = Registry::new();
    for (path, value) in &files {
        builder = builder
            .add(path_to_uri(path), value)
            .map_err(|error| unresolvable(base, &error))?;
    }
    let registry = builder
        .prepare()
        .map_err(|error| unresolvable(base, &error))?;
    let validator = jsonschema::options()
        .with_base_uri(base_uri(base))
        .with_registry(&registry)
        .should_validate_formats(true)
        .build(schema)
        .map_err(|error| refused(&error))?;
    Ok(SchemaValidator(validator))
}

/// `path` as a `file://` URI, percent-encoded.
///
/// `with_base_uri` takes a URI, not a path, and `jsonschema`'s own
/// `path_to_uri` is crate-private, so the encoding is this crate's. A space
/// becomes `%20`, and a Windows drive letter keeps its `:`.
fn path_to_uri(path: &Path) -> String {
    let text = crate::slash_path(path);
    let mut uri = String::from("file://");
    if !text.starts_with('/') {
        uri.push('/');
    }
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || "-._~/:".contains(ch) {
            uri.push(ch);
        } else {
            let mut buffer = [0; 4];
            for byte in ch.encode_utf8(&mut buffer).bytes() {
                let _ = write!(uri, "%{byte:02X}");
            }
        }
    }
    uri
}

/// `base` as the URI a `$ref` resolves against: [`path_to_uri`] with a trailing
/// slash. A relative reference then resolves inside the directory rather than
/// beside it.
fn base_uri(base: &Path) -> String {
    let mut uri = path_to_uri(base);
    if !uri.ends_with('/') {
        uri.push('/');
    }
    uri
}

/// The refusal of a `$ref` the registry cannot hold, led by `base`.
fn unresolvable(base: &Path, error: &jsonschema::ReferencingError) -> Problem {
    Problem::new(format!(
        "{}: {error}; write a `$ref` the validator can resolve",
        crate::display_path(base)
    ))
}

/// The refusal of a schema the validator will not compile, led by the JSON
/// pointer into it.
fn refused(error: &jsonschema::ValidationError<'_>) -> Problem {
    let pointer = error.instance_path().to_string();
    let key = if pointer.is_empty() {
        "#".to_owned()
    } else {
        format!("#{pointer}")
    };
    Problem::new(format!(
        "{key}: not a schema the validator accepts: {error}"
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::{FieldValidators, compile};
    use crate::config::tasks::FieldConfig;
    use crate::config::value_type::Shape;
    use crate::test_support::{tempdir, write_file};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;
    use std::path::Path;

    /// A directory the tests never write to, for a schema with no `$ref`.
    fn nowhere() -> &'static Path {
        Path::new("/nonexistent-config-dir")
    }

    #[test]
    fn resolves_a_reference_through_a_path_with_a_space() {
        let dir = tempdir();
        let base = dir.path().join("my schemas");
        write_file(&base, "x.json", r#"{"type": "string"}"#);
        let schema = json!({"$ref": "x.json"});
        let validator = compile(&schema, &base).expect("the reference resolves");
        assert!(validator.accepts(&json!("ok")));
        assert!(!validator.accepts(&json!(1)));
    }

    #[test]
    fn reports_a_missing_reference_before_the_validator_reads_it() {
        let dir = tempdir();
        let schema = json!({"$ref": "gone.json"});
        let problem = compile(&schema, dir.path()).expect_err("the file is missing");
        let tail = "gone.json: no such file; write the path relative to the config file";
        assert!(problem.text.ends_with(tail), "{}", problem.text);
    }

    #[test]
    fn asserts_format() {
        let schema = json!({"type": "string", "format": "date"});
        let validator = compile(&schema, nowhere()).expect("the schema compiles");
        assert!(validator.accepts(&json!("2026-01-31")));
        assert!(!validator.accepts(&json!("not-a-date")));
    }

    #[test]
    fn compiles_without_a_reference() {
        let schema = json!({
            "type": "object",
            "properties": {"a": {"type": "integer"}},
            "required": ["a"],
        });
        let validator = compile(&schema, nowhere()).expect("the schema compiles");
        assert!(validator.accepts(&json!({"a": 1})));
        assert!(!validator.accepts(&json!({"a": "1"})));
    }

    #[test]
    fn reports_a_schema_the_validator_refuses() {
        let schema = json!({"type": 5});
        let problem = compile(&schema, nowhere()).expect_err("`type` takes a string");
        assert!(problem.text.starts_with("#/type: "), "{}", problem.text);
    }

    /// One `[tasks.fields.<name>]` entry whose `type` is `schema`.
    fn field(schema: &Value) -> FieldConfig {
        FieldConfig {
            ty: Shape::from_schema(schema)
                .expect("the schema is in the subset")
                .into(),
            ..FieldConfig::default()
        }
    }

    #[test]
    fn compiles_every_field_and_answers_by_name() {
        let fields = BTreeMap::from([(
            "x-points".to_owned(),
            field(&json!({"type": "integer", "minimum": 1})),
        )]);
        let validators =
            FieldValidators::build(&fields, |_| nowhere().to_path_buf()).expect("it compiles");
        let validator = validators.get("x-points").expect("the field is declared");
        assert!(validator.accepts(&json!(1)));
        assert!(!validator.accepts(&json!(0)));
        assert!(validators.get("x-absent").is_none());
    }

    #[test]
    fn reports_a_field_schema_the_validator_refuses() {
        let fields = BTreeMap::from([(
            "x-machine".to_owned(),
            field(&json!({"type": "string", "pattern": "("})),
        )]);
        let problem = FieldValidators::build(&fields, |_| nowhere().to_path_buf())
            .expect_err("the pattern is not a regex");
        assert!(
            problem.text.starts_with(
                "tasks.fields.x-machine.type: #: not a schema the validator accepts: "
            ),
            "{}",
            problem.text
        );
        assert!(
            problem.text.contains("is not a \"regex\""),
            "{}",
            problem.text
        );
    }
}
