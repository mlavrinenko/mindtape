//! Load-time warnings: what a config stores that loads fine but is likely a
//! mistake. [`Config::validate`](crate::config::Config::validate) refuses what
//! cannot work, and this module only reports. A command still runs.
//!
//! No warning lives here at present. A stored filter that references an
//! undeclared `x-` field was the one. That filter is a load error today, and a
//! filter reads only a declared field, the same rule a task file follows.

use crate::config::Config;
use crate::problem::Problem;

/// Every warning for `config`, each prefixed by the dotted TOML path of the
/// filter it is about.
pub(crate) fn warnings(_config: &Config) -> Vec<Problem> {
    Vec::new()
}
