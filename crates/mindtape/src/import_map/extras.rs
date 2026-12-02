//! `extras:` (`x-<ns>` slots) passthrough: validated for the `x-` discipline
//! and the declared-or-retired set. A jq author's structural drops are their
//! own concern, not this layer's (see the module doc on `crate::import_map`).

use std::collections::BTreeMap;

use typst_harvest::HVal;

use super::report::ReportEntry;
use crate::config::Config;

/// Convert a canonical record's `extras` into `Task::extras`. An `x-<ns>` key
/// the project allows carries through as is: `[tasks.fields]` declares it or
/// `[tasks.retired]` lists it. A key missing the `x-` prefix violates the
/// discipline the prelude enforces structurally, so the mapper drops and
/// reports it. An undeclared `x-` name carries through with a reported
/// violation, and the add path's declaration check refuses the record before
/// it writes; the mapper never files what the loader would refuse. A retired
/// name passes this layer and the add path's retirement door decides whether
/// the status may keep it. Returns the converted map plus the keys carried through
/// unchanged (for [`super::ImportReport::carried_extras`]).
pub(crate) fn map_extras(
    canonical: &BTreeMap<String, HVal>,
    config: &Config,
    out: &mut Vec<ReportEntry>,
) -> (BTreeMap<String, HVal>, Vec<String>) {
    let mut extras = BTreeMap::new();
    let mut carried = Vec::new();
    for (key, value) in canonical {
        if !key.starts_with("x-") {
            out.push(ReportEntry::violated(
                "extras",
                format!("extras key `{key}` does not follow the `x-<ns>` discipline; dropped"),
            ));
            continue;
        }
        let retired = config.tasks.retired.fields.iter().any(|field| field == key);
        if !config.tasks.fields.contains_key(key) && !retired {
            out.push(ReportEntry::violated(
                "extras",
                format!(
                    "extras key `{key}` is not declared in [tasks.fields]; declare [tasks.fields.{key}] or list it in [tasks.retired]"
                ),
            ));
        }
        extras.insert(key.clone(), value.clone());
        carried.push(key.clone());
    }
    (extras, carried)
}
