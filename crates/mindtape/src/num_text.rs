//! A number as the text a task, a filter and a table show.
//!
//! One spelling, so a value a task writes, a value a filter compares and a
//! value a table prints cannot drift. A whole number prints without a decimal
//! point (`8`, not `8.0`), which is what a task file, a `--sort` key and a
//! `derived.<name>` cell all read back.

/// Format a number for display: a whole value prints as an integer, anything
/// else as its shortest exact decimal.
#[must_use]
pub fn format_num(num: f64) -> String {
    if num.fract() == 0.0 {
        // The value is whole; print it as an integer. Bounded by the configured
        // scale, so the conversion cannot meaningfully truncate.
        #[allow(clippy::cast_possible_truncation)]
        let whole = num.round() as i64;
        whole.to_string()
    } else {
        num.to_string()
    }
}

#[cfg(test)]
#[path = "num_text_tests.rs"]
mod tests;
