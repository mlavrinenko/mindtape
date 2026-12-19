//! End-to-end tests for the `key@path` operator: `mt add -- summary@notes.txt`
//!
//! Its whole design is that the slot's kind determines what the file's bytes
//! become, and that nothing between the file and the slot converts anything.
//! Only the binary proves it. The parser hands every operator the same
//! `RawValue::Str`, and the fill layer receives the same value for every kind.
//! Each test here reads the written task back.
//!
//! Its own binary rather than more of `add_e2e.rs`, along the same subject
//! seam `add_config_scaffold_e2e.rs` follows.

use crate::support;
use mindtape::test_support::write_file;
use std::path::Path;

/// Write the slot's input file and return a `slot@path` token.
fn slot_file(dir: &Path, slot: &str, name: &str, body: &str) -> String {
    write_file(dir, name, body);
    format!("{slot}@{}", mindtape::slash_path(&dir.join(name)))
}

fn slot_file_project(slot: &str, body: &str) -> (tempfile::TempDir, String) {
    let dir = support::project_with_slot_template();
    let token = slot_file(dir.path(), slot, "input.txt", body);
    (dir, token)
}

/// A `text` slot markup-escapes the file's bytes exactly as it escapes a
/// `--set` value. The file is a carrier and nothing more: prose that happens
/// to contain markup leaders is still prose, and it reads back as typed.
///
/// The docs spell the example `.txt` and never `.md`: nothing converts Markdown
/// to Typst, so a `#` in the file is a literal `#`, not a heading.
#[test]
fn a_text_slot_escapes_the_files_bytes_like_any_other_value() {
    let (dir, token) = slot_file_project("summary", &format!("{}\n", support::MARKUP_HAZARDS));

    let written = support::add_and_read(
        dir.path(),
        "from-file",
        &[
            "--set",
            "title=From file",
            "--set",
            "why=a note",
            "--",
            &token,
        ],
    );
    assert!(
        written.contains(r"create-\*star\* \_u\_ \$x\$ \#h \[b\] \<a> >g \@at"),
        "a text slot must escape a file's bytes: {written}"
    );
    support::check_ok(dir.path());
}

/// A `raw` slot splices the file verbatim, which is the case the operator
/// exists for. Write the `.typ`, check it, then file the task. The markup never
/// has to survive a shell argument.
#[test]
fn a_raw_slot_splices_the_file_verbatim() {
    let dir = support::project_with_raw_slot_template();
    let body = "- Carve the file along a seam that means something.\n\
                - Or raise its cap in `.linecop.yaml`, with a reason.\n";
    let token = slot_file(dir.path(), "summary", "remedy.typ", body);

    let written = support::add_and_read(
        dir.path(),
        "from-typ",
        &["--set", "title=From typ", "--", &token],
    );
    assert!(
        written.contains("- Or raise its cap in `.linecop.yaml`, with a reason."),
        "a raw slot must splice the file verbatim: {written}"
    );
    assert!(
        !written.contains(r"\`"),
        "a raw slot must not escape the file: {written}"
    );
    support::check_ok(dir.path());
}

/// The operator reads the file for every kind, not only the two the design
/// argues for. It is a carrier, not a converter. Gating it by kind would invent
/// a second diagnostic for a mistake the fill layer already reports by name,
/// and would buy nothing a caller can act on.
///
/// The trailing newline every editor writes is what makes this true in
/// practice rather than only on paper. An `int` slot fed `7\n` fills as `7`.
#[test]
fn a_typed_slot_reads_the_file_too() {
    let (dir, token) = slot_file_project("weight", "7\n");

    let written = support::add_and_read(
        dir.path(),
        "typed",
        &["--set", "title=Typed", "--set", "why=a note", "--", &token],
    );
    assert!(written.contains("x-weight: 7,"), "{written}");
    assert_eq!(
        support::at(&support::task_json(dir.path(), "typed"), "/extras/x-weight").as_f64(),
        Some(7.0)
    );
}

/// A file whose contents do not fit the slot fails at the same place a
/// `--set` value does, naming the slot. The fill layer's diagnostic covers
/// every kind, and the design puts the kind check there rather than upstream.
#[test]
fn a_file_that_does_not_fit_the_kind_fails_naming_the_slot() {
    let (dir, token) = slot_file_project("weight", "heavy\n");

    support::assert_refused_write(
        dir.path(),
        &[
            "add",
            "--name",
            "bad-typed",
            "--set",
            "title=Bad",
            "--set",
            "why=a note",
            "--",
            &token,
        ],
        "'weight'",
        "tasks/bad-typed.typ",
    );
}

/// Both carriers, one grammar: `--set` takes `@` exactly as the bare tokens
/// do. Asserting only the `--` form would let the flag form drift.
#[test]
fn the_set_flag_carries_the_file_operator_too() {
    let (dir, token) = slot_file_project("why", "because the file says so");
    support::add(dir.path(), &["Via set", "--set", &token]);

    assert_eq!(
        support::at(&support::task_json(dir.path(), "via-set"), "/links/0/note").as_str(),
        Some("because the file says so")
    );
}

/// An unreadable file must fail before `mt add` writes anything, naming the
/// slot as well as the path. One `mt add` can carry many tokens.
#[test]
fn an_unreadable_file_fails_before_writing() {
    let dir = support::project_with_slot_template();

    support::assert_refused_write(
        dir.path(),
        &["add", "Missing", "--", "summary@no/such/notes.txt"],
        "error: can't read slot file: 'no/such/notes.txt' for slot 'summary'",
        "tasks/missing.typ",
    );
}
