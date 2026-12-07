//! [`format_num`] prints a whole number without a decimal point.

use super::format_num;

#[test]
fn a_whole_number_prints_as_an_integer() {
    assert_eq!(format_num(8.0), "8");
    assert_eq!(format_num(0.0), "0");
    assert_eq!(format_num(-3.0), "-3");
}

#[test]
fn a_fractional_number_keeps_its_decimals() {
    assert_eq!(format_num(0.5), "0.5");
    assert_eq!(format_num(2.25), "2.25");
}
