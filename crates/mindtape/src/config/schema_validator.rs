//! The compiled JSON Schema validator behind a field's `type` or a collector's
//! `returns`.
//!
//! [`compile`] builds the validator the `refusal` read answers with. It takes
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
//! validator per `[tasks.fields.<name>]`, keyed by field name. The whole schema
//! compiles, `enum` included. A keyword `mt` dropped before compiling would
//! make a config that looks standard behave differently, and
//! `field_descriptor_validator_tests` holds the two readers to one answer.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use jsonschema::error::ValidationErrorKind;
use jsonschema::{Registry, Validator};
use serde_json::Value;

use crate::config::schema_subset;
use crate::config::tasks::FieldConfig;
use crate::config::value_type::Shape;
use crate::problem::Problem;

/// A schema compiled once, ready to accept or refuse a value.
///
/// Opaque: `jsonschema` stays out of this crate's public API, and the type
/// carries no `PartialEq`, `Serialize` or `Deserialize`, so it lives in a side
/// table keyed by field name rather than inside [`crate::config::Config`].
#[derive(Debug, Clone)]
pub struct SchemaValidator(Validator);

impl SchemaValidator {
    /// The first way `value` misses the schema, skipping every refusal `skip`
    /// answers for, or `None` when it meets the rest.
    ///
    /// A `oneOf` or `anyOf` failure reports at the value and carries each
    /// branch's own errors, so the deepest of them answers: the branch error
    /// specifies the leaf the union lost.
    #[must_use]
    pub fn refusal(&self, value: &Value, skip: impl Fn(&Refusal) -> bool) -> Option<Refusal> {
        self.0
            .iter_errors(value)
            .map(|error| {
                let mut kind = error.kind();
                let mut pointer = error.instance_path().to_string();
                while let ValidationErrorKind::OneOfNotValid { context }
                | ValidationErrorKind::AnyOf { context } = kind
                    && let Some(deepest) = context
                        .iter()
                        .flatten()
                        .max_by_key(|nested| nested.instance_path().as_str().len())
                {
                    kind = deepest.kind();
                    pointer = deepest.instance_path().to_string();
                }
                Refusal {
                    keyword: kind.keyword().to_owned(),
                    pointer,
                    options: options(kind),
                }
            })
            .find(|refusal| !skip(refusal))
    }
}

/// The values an `enum` allows, as the schema spells them, and nothing for
/// every other keyword.
fn options(kind: &ValidationErrorKind) -> Vec<Value> {
    match kind {
        ValidationErrorKind::Enum { options } => options.as_array().cloned().unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The keyword that refused a value, where in the value it sits, and the
/// values it allows.
///
/// The error type the validator gives borrows the value it read, and cannot
/// leave [`SchemaValidator`]. This is the part a message needs. `enum` quotes
/// the allowed values, and `type` states the shape. The pointer says which
/// entry of a list or which name of a record the keyword refused.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    /// The keyword that refused the value: `enum`, `type`, `minimum`.
    pub keyword: String,
    /// The JSON pointer into the value, empty for the value itself.
    pub pointer: String,
    /// The values an `enum` allows, as the schema spells them. Empty for
    /// every other keyword. A `const` arrives here as the one-element `enum`
    /// it means.
    pub options: Vec<Value>,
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
            let (schema, dir) = target(field.ty.ty(), &base(name));
            let validator = compile(&schema, &dir)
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

/// The schema to compile for `shape`, and the directory its `$ref`s resolve
/// against.
///
/// A reference compiles the shape its file resolved to, which carries every
/// keyword the load expanded, such as an `@dicts.<name>` entry of `enum`. That
/// shape's own `$ref`s resolve against the directory of the file the reference
/// named, the rule the load follows.
fn target(shape: &Shape, base: &Path) -> (Value, PathBuf) {
    let Shape::Ref(inner, text) = shape else {
        return (shape.to_validation_schema(), base.to_path_buf());
    };
    let dir = schema_subset::external(base, text)
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| base.to_path_buf());
    (inner.to_validation_schema(), dir)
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
    Problem::at(
        base,
        format!("{error}; write a `$ref` the validator can resolve"),
    )
}

/// The refusal of a schema the validator will not compile, led by the JSON
/// pointer into it. The message is `mt`'s own, so the library's text never
/// reaches the reader.
fn refused(error: &jsonschema::ValidationError<'_>) -> Problem {
    let pointer = error.instance_path().to_string();
    let key = if pointer.is_empty() {
        "#".to_owned()
    } else {
        format!("#{pointer}")
    };
    Problem::new(format!("{key}: not a schema the validator accepts"))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::{FieldValidators, SchemaValidator, compile};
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

    /// `validator` accepts `ok` and refuses `bad`.
    fn accepts_and_refuses(validator: &SchemaValidator, ok: &Value, bad: &Value) {
        assert!(validator.refusal(ok, |_| false).is_none(), "{ok}");
        assert!(validator.refusal(bad, |_| false).is_some(), "{bad}");
    }

    #[test]
    fn resolves_a_reference_through_a_path_with_a_space() {
        let dir = tempdir();
        let base = dir.path().join("my schemas");
        write_file(&base, "x.json", r#"{"type": "string"}"#);
        let schema = json!({"$ref": "x.json"});
        let validator = compile(&schema, &base).expect("the reference resolves");
        accepts_and_refuses(&validator, &json!("ok"), &json!(1));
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
        assert!(validator.refusal(&json!("2026-01-31"), |_| false).is_none());
        assert!(validator.refusal(&json!("not-a-date"), |_| false).is_some());
    }

    #[test]
    fn compiles_without_a_reference() {
        let schema = json!({
            "type": "object",
            "properties": {"a": {"type": "integer"}},
            "required": ["a"],
        });
        let validator = compile(&schema, nowhere()).expect("the schema compiles");
        assert!(validator.refusal(&json!({"a": 1}), |_| false).is_none());
        assert!(validator.refusal(&json!({"a": "1"}), |_| false).is_some());
    }

    #[test]
    fn reports_a_schema_the_validator_refuses() {
        let schema = json!({"type": 5});
        let problem = compile(&schema, nowhere()).expect_err("`type` takes a string");
        assert!(problem.text.starts_with("#/type: "), "{}", problem.text);
    }

    /// One `[tasks.fields.<name>]` entry whose `type` is a reference to
    /// `inner`.
    fn reference(inner: Shape) -> FieldConfig {
        FieldConfig {
            ty: Shape::Ref(Box::new(inner), "x.json".to_owned()).into(),
            ..FieldConfig::default()
        }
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

    /// Every field compiles and answers by name. The whole schema compiles,
    /// `enum` included: a keyword dropped before compiling would make a config
    /// that looks standard behave differently.
    #[test]
    fn compiles_every_field_and_answers_by_name() {
        let fields = BTreeMap::from([
            (
                "x-points".to_owned(),
                field(&json!({"type": "integer", "minimum": 1})),
            ),
            (
                "x-machine".to_owned(),
                field(&json!({"type": "string", "enum": ["alpha", "beta"]})),
            ),
        ]);
        let validators =
            FieldValidators::build(&fields, |_| nowhere().to_path_buf()).expect("it compiles");
        let points = validators.get("x-points").expect("the field is declared");
        assert!(points.refusal(&json!(1), |_| false).is_none());
        assert!(points.refusal(&json!(0), |_| false).is_some());
        let machine = validators.get("x-machine").expect("the field is declared");
        assert!(machine.refusal(&json!("alpha"), |_| false).is_none());
        assert!(machine.refusal(&json!("gamma"), |_| false).is_some());
        assert!(validators.get("x-absent").is_none());
    }

    /// A refusal quotes the keyword, the pointer into the value and the values
    /// an `enum` allows. A message can then say which entry of a list the
    /// keyword refused, and offer the nearest allowed value.
    #[test]
    fn a_refusal_names_the_keyword_the_pointer_and_the_options() {
        let schema = json!({"type": "array", "items": {"type": "string", "enum": ["a"]}});
        let validator = compile(&schema, nowhere()).expect("the schema compiles");
        let refusal = validator
            .refusal(&json!(["a", "b"]), |_| false)
            .expect("`b` is outside the enum");
        assert_eq!(refusal.keyword, "enum");
        assert_eq!(refusal.pointer, "/1");
        assert_eq!(refusal.options, [json!("a")]);
        assert!(validator.refusal(&json!(["a"]), |_| false).is_none());
        assert!(
            validator
                .refusal(&json!(["a", "b"]), |refusal| refusal.keyword == "enum")
                .is_none()
        );
    }

    /// A `oneOf` or `anyOf` failure reports at the value, and the branch error
    /// it carries specifies the leaf the union lost.
    #[test]
    fn a_union_refusal_names_the_leaf_its_branch_refused() {
        let branches = json!([
            {"const": "neutral"},
            {"type": "object", "properties": {"reason": {"type": "string", "enum": ["a", "b"]}}},
        ]);
        for keyword in ["oneOf", "anyOf"] {
            let schema = Value::Object(serde_json::Map::from_iter([(
                keyword.to_owned(),
                branches.clone(),
            )]));
            let validator = compile(&schema, nowhere()).expect("the schema compiles");
            let refusal = validator
                .refusal(&json!({"reason": "c"}), |_| false)
                .expect("`c` is outside the leaf's enum");
            assert_eq!(refusal.keyword, "enum", "{keyword}");
            assert_eq!(refusal.pointer, "/reason", "{keyword}");
            assert_eq!(refusal.options, [json!("a"), json!("b")], "{keyword}");
        }
    }

    /// A keyword other than `enum` carries no options, and a `const` arrives
    /// as the one-element `enum` it means, since a field compiles the shape its
    /// `type` read.
    #[test]
    fn a_refusal_carries_options_only_for_an_enum() {
        let below = json!({"type": "integer", "minimum": 1});
        let validator = compile(&below, nowhere()).expect("the schema compiles");
        let refusal = validator
            .refusal(&json!(0), |_| false)
            .expect("0 is below the minimum");
        assert_eq!(refusal.keyword, "minimum");
        assert!(refusal.options.is_empty(), "{:?}", refusal.options);
        let pinned = Shape::from_schema(&json!({"type": "string", "const": "bug"}))
            .expect("the schema is in the subset")
            .to_schema();
        let validator = compile(&pinned, nowhere()).expect("the schema compiles");
        let refusal = validator
            .refusal(&json!("feat"), |_| false)
            .expect("`feat` is not `bug`");
        assert_eq!(refusal.keyword, "enum");
        assert_eq!(refusal.options, [json!("bug")]);
    }

    /// A reference compiles the shape its file resolved to, so a keyword the
    /// load expanded reaches the validator.
    #[test]
    fn compiles_the_shape_a_reference_resolved_to() {
        let inner = Shape::from_schema(&json!({"type": "integer", "minimum": 1}))
            .expect("the schema is in the subset");
        let fields = BTreeMap::from([("x-points".to_owned(), reference(inner))]);
        let validators =
            FieldValidators::build(&fields, |_| nowhere().to_path_buf()).expect("it compiles");
        let refusal = validators
            .get("x-points")
            .expect("the field is declared")
            .refusal(&json!(0), |_| false)
            .expect("0 is below the minimum");
        assert_eq!(refusal.keyword, "minimum");
    }

    /// A reference compiles the shape its file resolved to against that file's
    /// directory. A chain that crosses a subdirectory compiles.
    #[test]
    fn compiles_a_reference_chain_that_crosses_a_subdirectory() {
        let dir = tempdir();
        write_file(dir.path(), "schemas/a.json", r#"{"$ref": "b.json"}"#);
        write_file(
            dir.path(),
            "schemas/b.json",
            r#"{"type": "integer", "minimum": 1}"#,
        );
        let ty = Shape::from_schema_at(&json!({"$ref": "schemas/a.json"}), dir.path())
            .expect("both files read");
        let fields = BTreeMap::from([(
            "x-points".to_owned(),
            FieldConfig {
                ty: ty.into(),
                ..FieldConfig::default()
            },
        )]);
        let validators =
            FieldValidators::build(&fields, |_| dir.path().to_path_buf()).expect("it compiles");
        let points = validators.get("x-points").expect("the field is declared");
        accepts_and_refuses(points, &json!(2), &json!(0));
    }

    #[test]
    fn reports_a_field_schema_the_validator_refuses() {
        let fields = BTreeMap::from([(
            "x-machine".to_owned(),
            field(&json!({"type": "string", "pattern": "("})),
        )]);
        let problem = FieldValidators::build(&fields, |_| nowhere().to_path_buf())
            .expect_err("the pattern is not a regex");
        assert_eq!(
            problem.text,
            "tasks.fields.x-machine.type: #: not a schema the validator accepts"
        );
    }
}
