//! The scalar vocabulary a `type` spells: one [`Atom`], and the [`Atoms`] a
//! union of them allows.

use serde_json::Value;
use typst_harvest::HVal;

/// A scalar atom, one entry of a `type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Atom {
    /// `true` or `false`, spelled `"boolean"`.
    Bool,
    /// A whole number, spelled `"integer"`. A float with a zero fractional part
    /// is one, the way JSON Schema reads the type.
    Int,
    /// A whole or fractional number, spelled `"number"`.
    Number,
    /// Text, spelled `"string"`.
    String,
    /// A path, spelled `{ type = "string", format = "path" }`.
    Path,
    /// A `YYYY-MM-DD` date, spelled `{ type = "string", format = "date" }`.
    Date,
    /// A `YYYY-MM-DDTHH:MM:SS` local timestamp, spelled
    /// `{ type = "string", format = "date-time" }`.
    DateTime,
}

impl Atom {
    // jscpd:ignore-start
    // A table of `(variant, spelling)` pairs: any two such tables share a
    // shape and nothing else, so there is no logic to extract.
    /// The atom as a config spells it: the JSON Schema type name, or `path`,
    /// `date` and `date-time` for the three string formats `Mindtape` reads.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bool => "boolean",
            Self::Int => "integer",
            Self::Number => "number",
            Self::String => "string",
            Self::Path => "path",
            Self::Date => "date",
            Self::DateTime => "date-time",
        }
    }
    // jscpd:ignore-end

    /// The JSON Schema `type` the atom sits on.
    pub(super) fn type_name(self) -> &'static str {
        match self {
            Self::Bool => "boolean",
            Self::Int => "integer",
            Self::Number => "number",
            Self::String | Self::Path | Self::Date | Self::DateTime => "string",
        }
    }

    /// The JSON Schema `format` the atom sits on, for the three string formats.
    pub(super) fn format(self) -> Option<&'static str> {
        match self {
            Self::Path => Some("path"),
            Self::Date => Some("date"),
            Self::DateTime => Some("date-time"),
            Self::Bool | Self::Int | Self::Number | Self::String => None,
        }
    }

    /// Whether the atom has a bare-string shorthand, which every atom but
    /// `date-time` does: `"number"`, `"path"`, `"date"`. A `date-time` is only
    /// ever `{ type = "string", format = "date-time" }`, so a writer must not
    /// print it as a `type` name.
    pub(super) const fn has_shorthand(self) -> bool {
        !matches!(self, Self::DateTime)
    }

    /// The atom as a TOML string, the shorthand `describe` prints.
    pub(super) fn spelled(self) -> String {
        quoted(self.as_str())
    }

    /// Whether `value` is one of this atom.
    fn accepts(self, value: &HVal) -> bool {
        match (self, value) {
            (Self::Bool, HVal::Bool(_))
            | (Self::Int, HVal::Int(_))
            | (Self::Number, HVal::Int(_) | HVal::Float(_))
            | (Self::String | Self::Path, HVal::Str(_))
            | (Self::Date, HVal::Date(_)) => true,
            // JSON Schema `integer` matches any number with a zero fractional
            // part, and `3.0` is one. A `nan` and an infinity have no zero
            // fractional part, and no JSON spelling either.
            (Self::Int, HVal::Float(num)) => num.is_finite() && num.fract() == 0.0,
            (Self::Date, HVal::Str(text)) => crate::date::parse_ymd(text).is_some(),
            (Self::DateTime, HVal::Str(text)) => crate::date::parse_datetime(text).is_some(),
            _ => false,
        }
    }
}

/// The scalar atoms a `type` allows, in the order the schema listed them, and
/// whether it also allows `null`.
///
/// One atom is the common case. `type = ["string", "null"]` is a union of one
/// atom and `null`, which is the nullable spelling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Atoms {
    /// The atoms the union allows, in listing order, without repeats.
    kinds: Vec<Atom>,
    /// Whether `null` is one of them.
    nullable: bool,
}

impl Atoms {
    /// The union of one atom.
    #[must_use]
    pub fn one(atom: Atom) -> Self {
        Self {
            kinds: vec![atom],
            nullable: false,
        }
    }

    /// The union of `kinds`, in listing order, and `null` when `nullable`.
    #[must_use]
    pub fn new(kinds: Vec<Atom>, nullable: bool) -> Self {
        let mut unique: Vec<Atom> = Vec::with_capacity(kinds.len());
        for atom in kinds {
            if !unique.contains(&atom) {
                unique.push(atom);
            }
        }
        Self {
            kinds: unique,
            nullable,
        }
    }

    /// Whether `null` is one of them.
    #[must_use]
    pub const fn is_nullable(&self) -> bool {
        self.nullable
    }

    /// The one atom the union allows, or `None` when it allows more than one.
    #[must_use]
    pub fn single(&self) -> Option<Atom> {
        match self.kinds.as_slice() {
            [atom] => Some(*atom),
            _ => None,
        }
    }

    /// Whether the union allows `atom`.
    #[must_use]
    pub fn allows(&self, atom: Atom) -> bool {
        self.kinds.contains(&atom)
    }

    /// The one atom the union allows when it allows no `null` and the atom has
    /// a bare-string shorthand, which `describe` prints as the shorthand.
    pub(super) fn bare(&self) -> Option<Atom> {
        match self.single() {
            Some(atom) if !self.nullable && atom.has_shorthand() => Some(atom),
            _ => None,
        }
    }

    /// The `type` keyword as the schema writes it.
    pub(super) fn type_schema(&self) -> Value {
        if let Some(atom) = self.single()
            && !self.nullable
        {
            return Value::String(atom.type_name().to_owned());
        }
        let mut names: Vec<Value> = self
            .kinds
            .iter()
            .map(|atom| Value::String(atom.type_name().to_owned()))
            .collect();
        if self.nullable {
            names.push(Value::String("null".to_owned()));
        }
        Value::Array(names)
    }

    /// The `format` the union sits on, which only one string atom carries.
    pub(super) fn format(&self) -> Option<&'static str> {
        match self.kinds.as_slice() {
            [atom] => atom.format(),
            _ => None,
        }
    }

    /// The union as a message names it: `a number`, `a string or null`.
    pub(crate) fn named(&self) -> String {
        let mut names: Vec<String> = self
            .kinds
            .iter()
            .map(|atom| article(atom.as_str()))
            .collect();
        if self.nullable {
            names.push("null".to_owned());
        }
        names.join(" or ")
    }

    /// `text` read as one entry of the union: the first of string, date,
    /// date-time, integer, number and boolean it allows, in that order.
    pub(super) fn parse_text(&self, text: &str) -> Option<HVal> {
        if self.allows(Atom::String) || self.allows(Atom::Path) {
            return Some(HVal::Str(text.to_owned()));
        }
        if self.allows(Atom::Date)
            && let Some((year, month, day)) = crate::date::parse_ymd(text)
        {
            return Some(HVal::Date(format!("{year:04}-{month:02}-{day:02}")));
        }
        if self.allows(Atom::DateTime)
            && let Some(text) = crate::date::parse_datetime(text)
        {
            return Some(HVal::Str(text));
        }
        if self.allows(Atom::Int)
            && let Ok(num) = text.parse::<i64>()
        {
            return Some(HVal::Int(num));
        }
        if self.allows(Atom::Number)
            && let Ok(num) = text.parse::<f64>()
        {
            return Some(HVal::Float(num));
        }
        if self.allows(Atom::Bool) {
            return match text {
                "true" => Some(HVal::Bool(true)),
                "false" => Some(HVal::Bool(false)),
                _ => None,
            };
        }
        None
    }

    /// Whether `value` is one of the union, `null` included when it allows it.
    pub(super) fn accepts(&self, value: &HVal) -> bool {
        if value.is_null() {
            return self.nullable;
        }
        self.kinds.iter().any(|atom| atom.accepts(value))
    }
}

/// `name` with the article a message reads it with: `a number`, `an integer`.
fn article(name: &str) -> String {
    let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {name}")
}

/// `text` as a TOML basic string.
pub(super) fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => {
                let code = ch as u32;
                out.push_str(&format!("\\u{code:04X}"));
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}
