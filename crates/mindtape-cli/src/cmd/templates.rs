//! `mt templates` lists every template `mt add` accepts, one line each: its
//! name, how many slots it declares, and which one `mt add` picks when the
//! caller names none.
//!
//! The listing reads the same template files `mt add` reads, so a template
//! added to a configured directory appears without a config change.

use std::path::Path;

use mindtape::{Config, load_config};
use serde::Serialize;

use crate::cmd::add::values::{default_template, read_template};
use crate::cmd::schema::TEMPLATES;
use crate::diag::Result;
use crate::render::envelope::Envelope;
use crate::render::widest;
use crate::util;

/// Arguments for `templates`.
#[derive(Debug, clap::Args)]
pub struct TemplatesArgs {
    /// Print JSON: each template's name, slots and default.
    #[arg(long)]
    pub json: bool,
}

/// One listed template.
#[derive(Debug, PartialEq, Eq)]
struct Template {
    /// The template's stem, as `mt add -t` takes it.
    name: String,
    /// How many `slot(...)` calls it declares.
    slots: usize,
    /// Whether `mt add` picks it when the caller names none.
    default: bool,
}

/// The JSON shape of one listed template.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct TemplateJson {
    /// The template's stem, as `mt add -t` takes it.
    pub name: String,
    /// How many `slot(...)` calls it declares.
    pub slots: usize,
    /// Whether `mt add` picks it when the caller names none.
    pub default: bool,
}

/// The JSON shape of `mt templates --json`.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct TemplatesPayload {
    /// Every template, in name order.
    pub templates: Vec<TemplateJson>,
}

/// Run `mt templates`.
///
/// # Errors
/// Returns an error if the project root does not resolve, its config fails to
/// load, or a template file fails to read.
pub fn run(args: &TemplatesArgs) -> Result<()> {
    let root = util::resolve_root()?;
    let config = load_config(&root)?;
    let templates = collect(&config, &root)?;
    let payload = TemplatesPayload {
        templates: templates.iter().map(template_json).collect(),
    };
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&Envelope::new(TEMPLATES, payload))?
        );
    } else {
        print!("{}", render(&templates));
    }
    Ok(())
}

/// Every template `mt add` accepts, in name order, with the slots it declares.
fn collect(config: &Config, root: &Path) -> Result<Vec<Template>> {
    let files = config.templates.files(root);
    let default = default_template(config, &files).ok();
    files
        .into_iter()
        .map(|(name, path)| {
            let source = read_template(path.as_deref())?;
            Ok(Template {
                slots: mindtape::discover_slots(&source).len(),
                default: default.as_ref() == Some(&name),
                name,
            })
        })
        .collect()
}

fn template_json(template: &Template) -> TemplateJson {
    TemplateJson {
        name: template.name.clone(),
        slots: template.slots,
        default: template.default,
    }
}

/// One row per template, aligned: name, slot count, and `default` on the one
/// `mt add` picks.
fn render(templates: &[Template]) -> String {
    if templates.is_empty() {
        return "no templates\n".to_owned();
    }
    let name_width = widest(templates.iter().map(|template| template.name.as_str()));
    let rows: Vec<(String, bool)> = templates
        .iter()
        .map(|template| {
            let row = format!(
                "{:<name_width$}  {}",
                template.name,
                mindtape::count(template.slots, "slot"),
            );
            (row, template.default)
        })
        .collect();
    let row_width = widest(rows.iter().map(|(row, _)| row.as_str()));
    let mut out = String::new();
    for (row, default) in rows {
        if default {
            out.push_str(&format!("{row:<row_width$}   default\n"));
        } else {
            out.push_str(&format!("{row}\n"));
        }
    }
    out
}

#[cfg(test)]
#[path = "templates_tests.rs"]
mod tests;
