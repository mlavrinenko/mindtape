//! Unit tests for the `WritableError` conversion: the field a refusal names,
//! and the hint a record field carries.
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

/// A record field and a dotted path name the hand edit that writes them until
/// `mt set` can.
#[test]
fn a_record_field_names_the_hand_edit() {
    let diag: Diag = WritableError::Record {
        field: "x-goals".to_owned(),
    }
    .into();
    assert_eq!(diag.kind(), Kind::Usage);
    assert_eq!(
        plain(&diag),
        "error: a record field is a hand edit: 'x-goals'\n\
         hint: edit the dict by hand and run mt check, until mt set writes a leaf\n"
    );
}
