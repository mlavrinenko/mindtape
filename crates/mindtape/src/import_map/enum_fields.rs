//! `kind:`/`tags:` policy mapping: enum membership and the tag allow-list.

use crate::config::Config;
use crate::model::field_descriptor::canonical_text;

use super::report::{MapOptions, ReportEntry};

/// Report when `kind` carries a value but the project declares a `kind` enum
/// and the value falls outside it. Never rewrites or drops `kind`: the mapped
/// [`crate::model::Task`] keeps whatever the record authored. `mt check`
/// re-flags it too if the record still fails after import.
pub(crate) fn check_kind(kind: Option<&str>, config: &Config, out: &mut Vec<ReportEntry>) {
    let Some(field) = config.tasks.fields.get("kind") else {
        return;
    };
    let Some(value) = kind else {
        return;
    };
    let ty = field.ty.ty();
    let values = ty.constraints().enum_literals();
    let allowed = |entry| canonical_text(ty, entry).as_deref() == Some(value);
    if !values.is_empty() && !values.iter().any(allowed) {
        out.push(ReportEntry::violated(
            "kind",
            format!("`{value}` is not an allowed kind"),
        ));
    }
}

/// Filter `tags` against `[tasks.tags] allowed`. By default the mapper keeps an
/// unlisted tag and reports it as a violation, or drops and reports it when
/// [`MapOptions::drop_unmapped_tags`] holds. An empty allow-list leaves every
/// tag untouched (unconstrained, matching `validate/mod.rs::check_tags`).
pub(crate) fn map_tags(
    tags: Vec<String>,
    config: &Config,
    opts: &MapOptions,
    out: &mut Vec<ReportEntry>,
) -> Vec<String> {
    let allowed = &config.tasks.tags.allowed;
    if allowed.is_empty() {
        return tags;
    }
    tags.into_iter()
        .filter_map(|tag| filter_tag(tag, allowed, opts, out))
        .collect()
}

fn filter_tag(
    tag: String,
    allowed: &[String],
    opts: &MapOptions,
    out: &mut Vec<ReportEntry>,
) -> Option<String> {
    if allowed.contains(&tag) {
        return Some(tag);
    }
    if opts.drop_unmapped_tags {
        out.push(ReportEntry::dropped(
            "tags",
            format!("`{tag}` is not an allowed tag; dropped"),
        ));
        None
    } else {
        out.push(ReportEntry::violated(
            "tags",
            format!("`{tag}` is not an allowed tag"),
        ));
        Some(tag)
    }
}
