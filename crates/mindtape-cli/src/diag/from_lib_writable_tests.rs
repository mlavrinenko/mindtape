//! Unit tests for the `WritableError` conversion: the field a refusal names,
//! and the hint a record field and a record leaf carry.
use mindtape::WritableError;

use super::{Diag, Kind, plain};

#[test]
fn a_writable_fields_many_values_and_wrong_shape_are_usage_errors() {
    for (err, expected) in [
        (
            WritableError::ManyValues {
                field: "title".to_owned(),
            },
            "error: one value is expected: 'title'\n",
        ),
        (
            WritableError::WrongShape {
                field: "tags".to_owned(),
            },
            "error: this value shape does not fit the field: 'tags'\n",
        ),
        (
            WritableError::NotABool {
                field: "x-shipped".to_owned(),
                value: "yes".to_owned(),
            },
            "error: true or false is expected: 'yes' for field 'x-shipped'\n",
        ),
    ] {
        let diag: Diag = err.into();
        assert_eq!(diag.kind(), Kind::Usage);
        assert_eq!(plain(&diag), expected);
    }
}

/// A record field, a list inside one, and a dotted path each name the hand edit
/// that writes them, and each says which shape it is.
#[test]
fn a_record_field_and_a_record_leaf_name_the_hand_edit() {
    for (err, expected) in [
        (
            WritableError::Record {
                field: "x-goals".to_owned(),
            },
            "error: a record field is a hand edit: 'x-goals'\n\
             hint: set one leaf at a time with mt set <task> <path>=<value>\n",
        ),
        (
            WritableError::ListLeaf {
                field: "x-goals.tags".to_owned(),
            },
            "error: a list inside a record is a hand edit: 'x-goals.tags'\n\
             hint: edit the list by hand and run mt check\n",
        ),
        (
            WritableError::Leaf {
                field: "x-machine.leaf".to_owned(),
            },
            "error: a record leaf is a hand edit: 'x-machine.leaf'\n\
             hint: set one leaf at a time with mt set <task> <path>=<value>\n",
        ),
    ] {
        let diag: Diag = err.into();
        assert_eq!(diag.kind(), Kind::Usage);
        assert_eq!(plain(&diag), expected);
    }
}
