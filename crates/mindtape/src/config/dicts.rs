//! `[dicts.<name>]` config: named sets of items.
//!
//! A dictionary specifies a set of items so more than one rule can share it.
//! It is a top-level section, sibling of `[views.<name>]`, because a set is not
//! a property of tasks. An allow-list, the filter language and a future consumer
//! all read the same name.
//!
//! An item is a value with properties. A property is a string, a number, a
//! boolean, or a list of strings. Three sources feed one set. `values` holds
//! plain values inline. `path` names a file relative to the project root: a
//! `.txt` file holds one value per line, and a `.toml` file holds `[[items]]`
//! records with a `value` and one key per property ([`dicts_parse.rs`]).
//! `include` merges other dicts by value, project or built-in: the including
//! dictionary's properties win, and an included property it does not set
//! survives ([`dicts_compile.rs`]). `case` decides how a lookup compares the
//! values: `fold` (the default) is ASCII-case-insensitive and lowercases each
//! value, `exact` is byte equality. Properties keep their spelling under
//! either case.
//!
//! Every item in a compiled dictionary carries the same property shape. A
//! missing property and a different type both fail the load, and the message
//! reports the item, the property and the two types.
//!
//! Two dictionaries come embedded in the binary under the reserved `mindtape-`
//! prefix ([`BUILTIN_PREFIX`]): `mindtape-verbs` and `mindtape-dev-verbs`. They
//! are always compiled, declared or not, so a project may `include` either
//! without restating it. Naming a project dict `mindtape-*` is a config error,
//! and the namespace stays the tool's.
//!
//! The loader checks everything once, at config load ([`compile_dicts`]), never
//! per task. The whole section either compiles or fails as one message. The
//! result rides on the config as a [`DictCache`]. A filter's dictionary
//! membership test runs wherever a filter runs, and none of those call sites
//! has a project root to re-read the section with.
//!
//! [`dicts_parse.rs`]: crate::config::dicts_parse
//! [`dicts_compile.rs`]: crate::config::dicts_compile

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, LazyLock};

use serde::{Deserialize, Serialize};

use crate::config::name_cycle::find_cycle;
use crate::problem::Problem;
use crate::suggest::Unknown;

pub use super::dicts_compile::compile_dicts;
pub(crate) use super::dicts_compile::compile_dicts_rootless;
use super::dicts_parse::parse_text;

/// The dictionary-name prefix reserved for the sets `mt` embeds. A project dict
/// carrying it is a config error.
pub const BUILTIN_PREFIX: &str = "mindtape-";

/// The dictionaries embedded in the binary, in declaration order. Each text is
/// the data file verbatim, header comments included. They parse as comments
/// under the same reader a project's `path` file goes through, and the embedded
/// files document their own provenance without a second format.
pub(super) const BUILTIN_SOURCES: &[(&str, &str)] = &[
    ("mindtape-verbs", include_str!("../dicts/verbs.txt")),
    ("mindtape-dev-verbs", include_str!("../dicts/dev-verbs.txt")),
];

/// The names of the built-in dictionaries, in declaration order.
#[must_use]
pub fn builtin_dict_names() -> Vec<&'static str> {
    BUILTIN_SOURCES.iter().map(|(name, _)| *name).collect()
}

/// One named set, as declared in config.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq, schemars::JsonSchema)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct DictSpec {
    /// Values written inline, each with no properties.
    pub values: Vec<String>,
    /// A file of items, relative to the project root, or to the directory of
    /// the pack that declares the dictionary. A `.txt` file holds one value
    /// per line: the reader skips blank lines and lines whose first non-blank
    /// character is `#`, and trims each value. A `.toml` file holds `[[items]]`
    /// records: a `value` string plus one key per property, and every item
    /// carries the same properties. May leave the root
    /// (`../shared/verbs.txt`), the same rule `[[typst.local-packages]] path`
    /// follows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Other dictionaries, project or built-in, whose items the compiler
    /// merges in by value. The including dictionary's properties win, and an
    /// included property it does not set survives. The values arrive raw, and
    /// this dictionary's own `case` decides how they compare.
    pub include: Vec<String>,
    /// How a lookup compares against the values. `fold` (the default) is
    /// ASCII-case-insensitive and lowercases each value. `exact` is byte
    /// equality. Properties keep their spelling under either case.
    pub case: DictCase,
}

/// How a compiled dictionary compares a lookup against its values.
#[derive(
    Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum DictCase {
    /// ASCII-case-insensitive: a capitalised title word matches a lowercase
    /// value. The default, and the one that lowercases the stored values.
    #[default]
    Fold,
    /// Byte equality.
    Exact,
}

/// Where a compiled dictionary's items came from: written inline, or the
/// dictionaries it merges in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum DictSource {
    /// `values`, a `path` file, or a built-in data file.
    #[default]
    Inline,
    /// The dictionaries named by `include`, in declaration order.
    Include(Vec<String>),
}

/// One property value an item carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(untagged)]
pub enum DictValue {
    /// A string.
    String(String),
    /// An integer or a float.
    Number(serde_json::Number),
    /// A boolean.
    Bool(bool),
    /// A list of strings.
    List(Vec<String>),
}

impl DictValue {
    /// The type name a shape mismatch reports.
    pub(super) fn type_name(&self) -> &'static str {
        match self {
            Self::String(_) => "string",
            Self::Number(_) => "number",
            Self::Bool(_) => "boolean",
            Self::List(_) => "list of strings",
        }
    }
}

impl fmt::Display for DictValue {
    /// The value as `mt dicts <name>` prints it: text unquoted, a number and a
    /// boolean as they are, a list in brackets.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::String(text) => f.write_str(text),
            Self::Number(number) => write!(f, "{number}"),
            Self::Bool(flag) => write!(f, "{flag}"),
            Self::List(values) => write!(f, "[{}]", values.join(", ")),
        }
    }
}

/// The properties one compiled item carries, sorted by property name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DictItem {
    pub(super) properties: BTreeMap<String, DictValue>,
}

impl DictItem {
    /// The properties this item carries, sorted by name.
    #[must_use]
    pub fn properties(&self) -> &BTreeMap<String, DictValue> {
        &self.properties
    }

    /// Whether this item carries no property, as a `.txt` value does.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        self.properties.is_empty()
    }
}

/// One compiled dictionary, holding the resolved items already normalised for
/// the case policy, so a lookup is a map probe and nothing more.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dict {
    items: BTreeMap<String, DictItem>,
    case: DictCase,
    source: DictSource,
}

impl Dict {
    /// Compile `items` under `case`. The keys are already normalised.
    pub(super) fn new(
        items: BTreeMap<String, DictItem>,
        case: DictCase,
        source: DictSource,
    ) -> Self {
        Self {
            items,
            case,
            source,
        }
    }

    /// `value` as this dictionary's items store it: folded under `fold`.
    fn probe<'v>(&self, value: &'v str) -> Cow<'v, str> {
        match self.case {
            DictCase::Exact => Cow::Borrowed(value),
            DictCase::Fold => Cow::Owned(value.to_ascii_lowercase()),
        }
    }

    /// Is `value` in this dictionary, under its own case policy?
    #[must_use]
    pub fn contains(&self, value: &str) -> bool {
        self.items.contains_key(self.probe(value).as_ref())
    }

    /// Up to `limit` values nearest to `value` by edit distance, under this
    /// dictionary's case policy: nearest first, ties in value order.
    #[must_use]
    pub fn nearest(&self, value: &str, limit: usize) -> Vec<String> {
        crate::suggest::nearest_few(&self.probe(value), self.entries(), limit)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// How this dictionary compares a lookup.
    #[must_use]
    pub fn case(&self) -> DictCase {
        self.case
    }

    /// Where its items came from: inline, or the dictionaries it includes.
    #[must_use]
    pub fn source(&self) -> &DictSource {
        &self.source
    }

    /// How many items it resolved to.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// A compiled dictionary is never empty (that is a config error), so this is
    /// always `false`. It exists because `len` without it is a clippy lint.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The values as stored (lowercase under `fold`), sorted.
    pub fn entries(&self) -> impl Iterator<Item = &str> {
        self.items.keys().map(String::as_str)
    }

    /// Every item with its value, sorted by value.
    pub fn items(&self) -> impl Iterator<Item = (&str, &DictItem)> {
        self.items
            .iter()
            .map(|(value, item)| (value.as_str(), item))
    }

    /// The properties of `value`, under this dictionary's case policy.
    #[must_use]
    pub fn properties(&self, value: &str) -> Option<&BTreeMap<String, DictValue>> {
        self.items
            .get(self.probe(value).as_ref())
            .map(DictItem::properties)
    }

    /// Every property name the items carry, sorted. Every item carries the same
    /// shape. The first item's keys are the dictionary's properties. Empty for
    /// a dictionary of plain values.
    #[must_use]
    pub fn property_names(&self) -> Vec<&str> {
        self.items.values().next().map_or_else(Vec::new, |item| {
            item.properties.keys().map(String::as_str).collect()
        })
    }
}

/// Every compiled dictionary for a project: the declared `[dicts.<name>]`
/// sections plus the built-ins, which are always present.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dicts(pub(super) BTreeMap<String, Dict>);

impl Dicts {
    /// The dictionary named `name`, or `None` if no such dictionary exists.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Dict> {
        self.0.get(name)
    }

    /// Is `value` in the dictionary named `name`? An unknown name reads as a
    /// miss, and the caller validates the name where it appears.
    #[must_use]
    pub fn contains(&self, name: &str, value: &str) -> bool {
        self.get(name).is_some_and(|dict| dict.contains(value))
    }

    /// Every compiled dictionary name, sorted.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// Every compiled dictionary with its name, sorted by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Dict)> {
        self.0.iter().map(|(name, dict)| (name.as_str(), dict))
    }
}

/// The built-in dictionaries alone, compiled once per process. Cloning a
/// [`DictCache`] is an [`Arc`] bump off this, so a `Config` carrying no
/// `[dicts]` section costs one pointer rather than every item.
static BUILTIN_DICTS: LazyLock<Arc<Dicts>> = LazyLock::new(|| Arc::new(builtin_dicts()));

/// Compile the embedded dictionaries directly, bypassing [`compile_dicts`]:
/// they have no `path`, no `include` and no way to fail, so building them here
/// needs no `Result` for a caller to swallow.
fn builtin_dicts() -> Dicts {
    Dicts(
        BUILTIN_SOURCES
            .iter()
            .map(|(name, text)| {
                let items = parse_text(text)
                    .into_iter()
                    .map(|item| {
                        (
                            item.value,
                            DictItem {
                                properties: item.properties,
                            },
                        )
                    })
                    .collect();
                (
                    (*name).to_owned(),
                    Dict::new(items, DictCase::Fold, DictSource::Inline),
                )
            })
            .collect(),
    )
}

/// The compiled `[dicts]` section as [`crate::config::Config`] carries it, so
/// a filter's dictionary membership test has the values without a project
/// root in hand.
///
/// A cache, not a declaration, so [`PartialEq`] here is always `true`. Its
/// contents are a function of the `[dicts]` section (which `Config` compares,
/// field by field) and of the project root a `path` entry resolves against,
/// which `Config` does not carry at all. Comparing the cache would make two
/// configs with byte-identical declared settings unequal for having loaded from
/// different directories, a distinction `Config` equality has never claimed to
/// draw.
///
/// It defaults to the built-ins alone, so a filter testing membership in
/// `mindtape-verbs` resolves against any `Config`, including `Config::default()`
/// and one deserialized without ever touching a filesystem.
#[derive(Debug, Clone)]
pub struct DictCache(Arc<Dicts>);

impl Default for DictCache {
    fn default() -> Self {
        Self(Arc::clone(&BUILTIN_DICTS))
    }
}

impl PartialEq for DictCache {
    /// Always equal. See the type's own documentation for why a derived
    /// comparison would be the wrong answer.
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl From<Dicts> for DictCache {
    fn from(dicts: Dicts) -> Self {
        Self(Arc::new(dicts))
    }
}

impl DictCache {
    /// The compiled dictionaries this cache holds.
    #[must_use]
    pub fn dicts(&self) -> &Dicts {
        &self.0
    }

    /// The shared compiled dictionaries, for a caller that caches work by
    /// identity rather than rebuilding it per call.
    #[must_use]
    pub(crate) fn shared(&self) -> Arc<Dicts> {
        Arc::clone(&self.0)
    }
}

/// The checks that don't touch the filesystem: the reserved prefix, a dict with
/// no source at all, an unknown `include` target (with a nearest-match
/// suggestion), and an `include` cycle. Returns one message per problem.
///
/// Run from [`crate::config::Config::validate`], so every path that validates a
/// config catches them, and again from [`compile_dicts`], which also needs the
/// graph proven acyclic before it walks it.
#[must_use]
pub fn validate_dicts(dicts: &BTreeMap<String, DictSpec>) -> Vec<Problem> {
    let mut problems = Vec::new();
    let known: Vec<String> = builtin_dict_names()
        .into_iter()
        .map(ToOwned::to_owned)
        .chain(dicts.keys().cloned())
        .collect();
    let mut refs: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (name, spec) in dicts {
        if name.starts_with(BUILTIN_PREFIX) {
            problems.push(Problem::new(format!(
                "dicts.{name}: reserved prefix: {}",
                super::quote(BUILTIN_PREFIX)
            )));
        }
        if spec.values.is_empty() && spec.include.is_empty() && spec.path.is_none() {
            problems.push(Problem::new(format!(
                "dicts.{name}: no source: set values, path or include"
            )));
        }
        for target in &spec.include {
            if !known.contains(target) {
                problems.push(
                    Problem::new(format!(
                        "dicts.{name}.include: unknown dict: {}",
                        super::quote(target)
                    ))
                    .with(Unknown::among(target, known.iter().map(String::as_str))),
                );
            }
        }
        refs.insert(name.as_str(), spec.include.clone());
    }
    if let Some(cycle) = find_cycle(&refs) {
        problems.push(Problem::new(format!(
            "dicts: include cycle: {}",
            cycle.join(" -> ")
        )));
    }
    problems
}

#[cfg(test)]
#[path = "dicts_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "dicts_properties_tests.rs"]
mod properties_tests;
