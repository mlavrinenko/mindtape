//! A breach's library hint, rendered as a `hint:` line under the error.

use super::from_lib_tests::breach;
use super::{Diag, plain};

/// A check that knows the key fixing the breach words it as a hint.
#[test]
fn a_breach_carries_the_library_s_next_step_as_a_hint() {
    let mut violation = breach();
    violation.hint = Some("declare `type = \"number\"` in [tasks.fields.x-points]".to_owned());
    assert_eq!(
        plain(&Diag::from(&violation)),
        "error: tasks/x.typ:2: rules.one-wip: finish the task in progress\n\
         hint: declare `type = \"number\"` in [tasks.fields.x-points]\n"
    );
}
