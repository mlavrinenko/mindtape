//! The old walk's refusals over a `links` edge list, kept until
//! `delete-evalexpr`. The native Typst spelling in `links_tests.rs` reads the
//! list as records, so `.any(...)` and `.len()` answer where the old text calls
//! refused.

use crate::config::Config;
use crate::filter::Filter;
use crate::filter::tests::sample;

/// The message `expr` fails with on the sample task.
fn rejects(expr: &str) -> String {
    Filter::parse_old(expr)
        .unwrap()
        .matches(&sample(), &Config::default())
        .unwrap_err()
        .to_string()
}

/// Every comparison refuses an edge list too. A quiet answer would read as
/// "no edge matches", which is a claim about edges the call never made.
#[test]
fn a_comparison_refuses_an_edge_list() {
    for expr in ["links == \"depends-on\"", "links != \"depends-on\""] {
        let err = rejects(expr);
        assert!(err.contains("a list of edge records"), "{expr}: {err}");
    }
}
