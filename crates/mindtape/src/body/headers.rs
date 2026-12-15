//! Config types for `[tasks.body.headers]`, the body-header gating rules
//! ([`HeaderRuleConfig`]) compiled into `artifact-gate` rules by [`crate::body::gate`].

use std::collections::HashMap;

use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::config::serialize_labels;

/// Rules for the headings a task body must or must not have.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct HeadersConfig {
    /// Ordered list of heading gating rules.
    pub rules: Vec<HeaderRuleConfig>,
}

/// One heading rule for a task body.
///
/// `action` selects what the rule checks and which fields apply.
/// - `require`, `forbid` and `unique` count how many headings `path` matches.
/// - `order` makes `before` headings come ahead of `after` headings.
/// - `allowlist` lets only the `allowed` headings appear under `scope` (the top
///   level when omitted).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HeaderRuleConfig {
    /// The name a report shows for the rule (`body.headers.rules.<name>`).
    /// Optional: an unnamed rule reports by its position instead
    /// (`body.headers.rules[0]`). Two rules in this array sharing a name is a
    /// config error that reports both.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Whether the target headings must exist, must not, or must be unique, or
    /// whether this is an `order`/`allowlist` rule.
    pub action: HeaderAction,
    /// Path through the heading tree (`require`, `forbid`, `unique`).
    #[serde(default)]
    pub path: Vec<HeaderPathSegment>,
    /// Path whose headings must come first (`order`).
    #[serde(default)]
    pub before: Vec<HeaderPathSegment>,
    /// Path whose headings must come after (`order`).
    #[serde(default)]
    pub after: Vec<HeaderPathSegment>,
    /// Path selecting the scopes whose children the rule constrains
    /// (`allowlist`). Omit it to constrain top-level headings.
    #[serde(default)]
    pub scope: Vec<HeaderPathSegment>,
    /// The permitted headings (`allowlist`).
    #[serde(default)]
    pub allowed: Vec<HeaderPathSegment>,
    /// Optional filter expression gating this rule to matching tasks only.
    #[schemars(extend("x-expression" = "filter"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// Override for the default violation message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// One step in a heading path.
///
/// - A bare TOML string is an exact, case-sensitive, direct-child match.
/// - `{ match = "regex" }` is a regex match, and `recursive = true` finds any
///   descendant.
#[derive(Debug, Clone, PartialEq)]
pub enum HeaderPathSegment {
    /// Exact heading text, direct-child position.
    Exact(String),
    /// Regex heading text pattern.
    Pattern {
        /// Rust regex pattern matched against heading text.
        pattern: String,
        /// Search any descendant (`true`) or only direct children (`false`, default).
        recursive: bool,
    },
}

impl HeaderRuleConfig {
    /// The name this rule reports under: `body.headers.rules.<name>` if it has
    /// one, else its position, `body.headers.rules[<index>]`. That is the same
    /// name-or-position fallback [`crate::rules::RuleSpec::label`] uses for
    /// `[[tasks.rules]]`.
    #[must_use]
    pub fn label(&self, index: usize) -> String {
        rule_label(self.name.as_deref(), "body.headers.rules", index)
    }
}

/// The name a body rule reports under: its `name` if it has one, else its
/// position in the array. Shared by [`HeaderRuleConfig::label`] and
/// `ContentRuleConfig::label` in [`crate::body::content`], since a
/// `[[tasks.body.headers.rules]]` entry and a `[[tasks.body.content.rules]]`
/// one report the same way. Only the array's own dotted path (`prefix`)
/// differs.
#[must_use]
pub(crate) fn rule_label(name: Option<&str>, prefix: &str, index: usize) -> String {
    match name {
        Some(name) => format!("{prefix}.{name}"),
        None => format!("{prefix}[{index}]"),
    }
}

/// Cross-check one body-rule array (`prefix` is its dotted TOML path, such as
/// `tasks.body.headers.rules`) for a name two entries share, returning
/// one problem per collision that reports both positions. An absent (`None`)
/// name never collides. Only two rules that both opted into a name can clash.
pub(crate) fn duplicate_rule_names<'a>(
    names: impl Iterator<Item = Option<&'a str>>,
    prefix: &str,
) -> Vec<String> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut problems = Vec::new();
    for (index, name) in names.enumerate() {
        let Some(name) = name else { continue };
        if let Some(&first) = seen.get(name) {
            problems.push(format!(
                "{prefix}[{index}]: duplicate name '{name}', already used by {prefix}[{first}]"
            ));
        } else {
            seen.insert(name, index);
        }
    }
    problems
}

/// The shape of a header rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderAction {
    /// The path must match at least one heading.
    Require,
    /// The path must match no headings.
    Forbid,
    /// The path must match exactly one heading.
    Unique,
    /// `before` headings must precede `after` headings.
    Order,
    /// The rule permits only the `allowed` headings under the scope.
    Allowlist,
}

impl<'de> Deserialize<'de> for HeaderPathSegment {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct SegVisitor;

        impl<'de> serde::de::Visitor<'de> for SegVisitor {
            type Value = HeaderPathSegment;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a string or '{ match = \"...\", recursive = bool }'")
            }

            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(HeaderPathSegment::Exact(value.to_owned()))
            }

            fn visit_map<M: serde::de::MapAccess<'de>>(
                self,
                mut map: M,
            ) -> Result<Self::Value, M::Error> {
                let mut pattern: Option<String> = None;
                let mut recursive = false;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "match" => pattern = Some(map.next_value()?),
                        "recursive" => recursive = map.next_value()?,
                        other => {
                            return Err(serde::de::Error::unknown_field(
                                other,
                                &["match", "recursive"],
                            ));
                        }
                    }
                }
                let pattern = pattern.ok_or_else(|| serde::de::Error::missing_field("match"))?;
                Ok(HeaderPathSegment::Pattern { pattern, recursive })
            }
        }

        deserializer.deserialize_any(SegVisitor)
    }
}

impl Serialize for HeaderPathSegment {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Exact(text) => serializer.serialize_str(text),
            Self::Pattern { pattern, recursive } => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("match", pattern)?;
                map.serialize_entry("recursive", recursive)?;
                map.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for HeaderAction {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let text = String::deserialize(deserializer)?;
        match text.as_str() {
            "require" => Ok(Self::Require),
            "forbid" => Ok(Self::Forbid),
            "unique" => Ok(Self::Unique),
            "order" => Ok(Self::Order),
            "allowlist" => Ok(Self::Allowlist),
            other => Err(serde::de::Error::custom(format!(
                "invalid action '{other}'; expected `require`, `forbid`, `unique`, \
                 `order`, or `allowlist`"
            ))),
        }
    }
}

serialize_labels!(HeaderAction {
    Self::Require => "require",
    Self::Forbid => "forbid",
    Self::Unique => "unique",
    Self::Order => "order",
    Self::Allowlist => "allowlist",
});

/// Load-time checks for `[[tasks.body.headers.rules]]`: no two entries share
/// a `name`, and each `when` compiles and answers over a probe task.
pub(crate) fn validate_header_rules(
    config: &crate::config::Config,
) -> Vec<crate::problem::Problem> {
    let mut problems: Vec<crate::problem::Problem> = duplicate_rule_names(
        config
            .tasks
            .body
            .headers
            .rules
            .iter()
            .map(|rule| rule.name.as_deref()),
        "tasks.body.headers.rules",
    )
    .into_iter()
    .map(crate::problem::Problem::from)
    .collect();
    let probe = crate::filter::probe_task(config);
    for (index, rule) in config.tasks.body.headers.rules.iter().enumerate() {
        if let Some(when) = &rule.when
            && let Some(problem) = crate::filter::expr_problem_in_set(when, &probe, config)
        {
            problems.push(problem.under(&format!("tasks.body.headers.rules[{index}].when")));
        }
    }
    problems
}
