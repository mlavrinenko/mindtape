//! The type expression a field's `type` or a collector's `returns` spells.
//!
//! An atom (`bool`, `int`, `number`, `string`, `path`, `date`), a one-element
//! list `[T]`, or a record `{ field = T }`. The regex collector accepts only
//! `["string"]` or `["path"]`, and the Typst collector accepts every shape.

use std::collections::BTreeMap;
use std::fmt;

use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use typst_harvest::HVal;

/// A type expression, written as an atom, a one-element list `[T]`, or a
/// record `{ field = T }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueType {
    /// A scalar type.
    Atom(ValueAtom),
    /// A list of one type, written `[T]`.
    List(Box<ValueType>),
    /// A record of named fields, written `{ field = T }`.
    Record(BTreeMap<String, ValueType>),
}

/// One atom of a [`ValueType`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueAtom {
    /// `true` or `false`.
    Bool,
    /// A whole number.
    Int,
    /// A whole or fractional number.
    Number,
    /// Text.
    String,
    /// A path, read as text but counted by `count_paths()`.
    Path,
    /// A `YYYY-MM-DD` date.
    Date,
}

impl ValueAtom {
    /// Parse one atom name.
    ///
    /// # Errors
    /// A message that specifies the unknown atom and the known ones.
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "bool" => Ok(Self::Bool),
            "int" => Ok(Self::Int),
            "number" => Ok(Self::Number),
            "string" => Ok(Self::String),
            "path" => Ok(Self::Path),
            "date" => Ok(Self::Date),
            other => Err(format!(
                "unknown type: {}; use bool, int, number, string, path or date",
                crate::config::quote(other)
            )),
        }
    }

    /// The atom as a config spells it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::Int => "int",
            Self::Number => "number",
            Self::String => "string",
            Self::Path => "path",
            Self::Date => "date",
        }
    }
}

impl ValueType {
    /// The type as a config spells it, such as `["path"]`.
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::Atom(atom) => atom.as_str().to_owned(),
            Self::List(inner) => format!("[{}]", inner.describe()),
            Self::Record(fields) => {
                let fields: Vec<String> = fields
                    .iter()
                    .map(|(name, ty)| format!("{name} = {}", ty.describe()))
                    .collect();
                format!("{{ {} }}", fields.join(", "))
            }
        }
    }

    /// Whether this is a scalar, which a filter may compare and `--sort` may
    /// order.
    #[must_use]
    pub fn is_scalar(&self) -> bool {
        matches!(self, Self::Atom(_))
    }

    /// The type of one record field, or `None` for a non-record or an unknown
    /// field.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&Self> {
        match self {
            Self::Record(fields) => fields.get(name),
            _ => None,
        }
    }

    /// The type one entry takes, which is a list's element type, an atom
    /// itself, and `None` for a record, whose values belong to its leaves. A
    /// `values` list and a `default` share this one descent. A list field's
    /// entries then meet the element type rather than the list.
    #[must_use]
    pub fn entry_type(&self) -> Option<&Self> {
        match self {
            Self::List(inner) => Some(inner),
            Self::Atom(_) => Some(self),
            Self::Record(_) => None,
        }
    }

    /// `text` read as one entry of this type, or `None` when this type takes no
    /// text entry or the text does not parse. A `date` comes back padded, so
    /// `2026-1-1` and `2026-01-01` read as one value.
    #[must_use]
    pub fn parse_text(&self, text: &str) -> Option<HVal> {
        match self {
            Self::Atom(ValueAtom::String | ValueAtom::Path) => Some(HVal::Str(text.to_owned())),
            Self::Atom(ValueAtom::Int) => text.parse().ok().map(HVal::Int),
            Self::Atom(ValueAtom::Number) => text.parse().ok().map(HVal::Float),
            Self::Atom(ValueAtom::Bool) => match text {
                "true" => Some(HVal::Bool(true)),
                "false" => Some(HVal::Bool(false)),
                _ => None,
            },
            Self::Atom(ValueAtom::Date) => {
                let (year, month, day) = crate::date::parse_ymd(text)?;
                Some(HVal::Date(format!("{year:04}-{month:02}-{day:02}")))
            }
            Self::List(_) | Self::Record(_) => None,
        }
    }

    /// Whether this is the output of a regex query: `["string"]` or
    /// `["path"]`.
    #[must_use]
    pub fn is_regex_output(&self) -> bool {
        matches!(
            self,
            Self::List(inner)
                if matches!(
                    inner.as_ref(),
                    Self::Atom(ValueAtom::String | ValueAtom::Path)
                )
        )
    }

    /// Whether this is a list of paths, which `count_paths()` reads.
    #[must_use]
    pub fn is_path_list(&self) -> bool {
        matches!(
            self,
            Self::List(inner) if matches!(inner.as_ref(), Self::Atom(ValueAtom::Path))
        )
    }

    /// Whether `value` matches this type.
    #[must_use]
    pub fn accepts(&self, value: &HVal) -> bool {
        match self {
            Self::Atom(atom) => match (atom, value) {
                (ValueAtom::Bool, HVal::Bool(_))
                | (ValueAtom::Int, HVal::Int(_))
                | (ValueAtom::Number, HVal::Int(_) | HVal::Float(_))
                | (ValueAtom::String | ValueAtom::Path, HVal::Str(_))
                | (ValueAtom::Date, HVal::Date(_)) => true,
                (ValueAtom::Date, HVal::Str(text)) => crate::date::parse_ymd(text).is_some(),
                _ => false,
            },
            Self::List(inner) => match value {
                HVal::Array(items) => items.iter().all(|item| inner.accepts(item)),
                _ => false,
            },
            Self::Record(fields) => match value {
                HVal::Dict(entries) => {
                    entries.len() == fields.len()
                        && fields.iter().all(|(name, ty)| {
                            entries.get(name).is_some_and(|value| ty.accepts(value))
                        })
                }
                _ => false,
            },
        }
    }
}

impl<'de> Deserialize<'de> for ValueType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct TypeVisitor;

        impl<'de> serde::de::Visitor<'de> for TypeVisitor {
            type Value = ValueType;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a type name, a one-element array `[T]`, or a record `{ field = T }`")
            }

            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
                ValueAtom::parse(value)
                    .map(ValueType::Atom)
                    .map_err(serde::de::Error::custom)
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let inner: Option<ValueType> = seq.next_element()?;
                let Some(inner) = inner else {
                    return Err(serde::de::Error::custom(
                        "a list type takes exactly one element: [T]",
                    ));
                };
                if seq.next_element::<ValueType>()?.is_some() {
                    return Err(serde::de::Error::custom(
                        "a list type takes exactly one element: [T]",
                    ));
                }
                Ok(ValueType::List(Box::new(inner)))
            }

            fn visit_map<M: serde::de::MapAccess<'de>>(
                self,
                mut map: M,
            ) -> Result<Self::Value, M::Error> {
                let mut fields = BTreeMap::new();
                while let Some((name, ty)) = map.next_entry::<String, ValueType>()? {
                    fields.insert(name, ty);
                }
                Ok(ValueType::Record(fields))
            }
        }

        deserializer.deserialize_any(TypeVisitor)
    }
}

impl Serialize for ValueType {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Atom(atom) => serializer.serialize_str(atom.as_str()),
            Self::List(inner) => {
                let mut seq = serializer.serialize_seq(Some(1))?;
                seq.serialize_element(inner.as_ref())?;
                seq.end()
            }
            Self::Record(fields) => {
                let mut map = serializer.serialize_map(Some(fields.len()))?;
                for (name, ty) in fields {
                    map.serialize_entry(name, ty)?;
                }
                map.end()
            }
        }
    }
}

impl schemars::JsonSchema for ValueType {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "ValueType".into()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        "mindtape::config::value_type::ValueType".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let inner = generator.subschema_for::<ValueType>();
        schemars::json_schema!({
            "description": "A type expression: one of `bool`, `int`, `number`, \
                `string`, `path` and `date`; a one-element array `[T]` for a \
                list; or a table `{ field = T }` for a record.",
            "oneOf": [
                {
                    "type": "string",
                    "enum": ["bool", "int", "number", "string", "path", "date"]
                },
                {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": 1,
                    "items": inner.clone(),
                    "description": "A list of one type, written `[T]`."
                },
                {
                    "type": "object",
                    "description": "A record of named fields, written `{ field = T }`.",
                    "additionalProperties": inner
                }
            ]
        })
    }
}

impl fmt::Display for ValueType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.describe())
    }
}

/// A field's `type`: the resolved [`ValueType`] and whether the config wrote
/// the key. A refusal states the type a project declared, or says the default
/// applies. The two cases read differently.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredType {
    /// The type the field holds, resolved.
    ty: ValueType,
    /// Whether the config wrote the `type` key.
    declared: bool,
}

impl DeclaredType {
    /// The type the field holds.
    #[must_use]
    pub const fn ty(&self) -> &ValueType {
        &self.ty
    }

    /// Whether the config wrote the `type` key.
    #[must_use]
    pub const fn is_declared(&self) -> bool {
        self.declared
    }
}

impl Default for DeclaredType {
    fn default() -> Self {
        Self {
            ty: ValueType::Atom(ValueAtom::String),
            declared: false,
        }
    }
}

/// A type a caller names is a declared one, so a programmatically built config
/// reads what a parsed one reads.
impl From<ValueType> for DeclaredType {
    fn from(ty: ValueType) -> Self {
        Self { ty, declared: true }
    }
}

impl<'de> Deserialize<'de> for DeclaredType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(Self {
            ty: ValueType::deserialize(deserializer)?,
            declared: true,
        })
    }
}

impl Serialize for DeclaredType {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.ty.serialize(serializer)
    }
}

impl schemars::JsonSchema for DeclaredType {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        ValueType::schema_name()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        ValueType::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        ValueType::json_schema(generator)
    }
}

#[cfg(test)]
#[path = "value_type_tests.rs"]
mod tests;
