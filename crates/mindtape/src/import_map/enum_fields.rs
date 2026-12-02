//! `tags:` policy mapping: the tag allow-list.

use crate::config::Config;

use super::report::{MapOptions, ReportEntry};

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
