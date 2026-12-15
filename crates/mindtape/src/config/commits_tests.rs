#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use super::check_commit;
use crate::commit::CommitRecord;
use crate::config::parse_config;
use crate::shell::ConfigCommand;
use crate::validate::severity::Severity;

fn record(refs: &[&str], tasks_only: bool) -> CommitRecord {
    CommitRecord {
        subject: "feat: parse".to_owned(),
        refs: refs.iter().map(|r| (*r).to_owned()).collect(),
        files: vec!["src/lib.rs".to_owned()],
        changed_tasks: Vec::new(),
        renamed_from: Vec::new(),
        tasks_only,
        in_range: false,
        is_merge: false,
        tasks: Vec::new(),
        trailers: Vec::new(),
    }
}

const RULE: &str = "[[commits.rules]]\nname = \"name-task-in-refs-trailer\"\n\
     when = 'not tasks-only'\nassert = 'refs.len() > 0'\nmessage = \"name it\"\n";

#[test]
fn the_trailer_defaults_to_refs() {
    assert_eq!(parse_config("").unwrap().commits.trailer, "Refs");
}

#[test]
fn a_message_command_is_optional_and_must_not_be_blank() {
    assert!(parse_config("").unwrap().commits.run.is_none());

    let config = parse_config("[commits]\nrun = [\"bash\", \"check.sh\"]\n").unwrap();
    assert_eq!(
        config.commits.run,
        Some(ConfigCommand::Argv(vec![
            "bash".to_owned(),
            "check.sh".to_owned()
        ]))
    );

    let blank = parse_config("[commits]\nrun = \"  \"\n").unwrap();
    let problems = blank.validate().unwrap_err();
    assert!(
        problems.contains("commits.run: must name a command"),
        "{problems}"
    );
}

#[test]
fn has_task_rules_is_true_only_for_a_task_scope_rule() {
    assert!(!parse_config("").unwrap().commits.has_task_rules());
    assert!(
        !parse_config("[[commits.rules]]\nassert = 'refs.len() > 0'\n")
            .unwrap()
            .commits
            .has_task_rules(),
        "a commit-scope rule does not need the commit's states"
    );
    assert!(
        parse_config("[[commits.rules]]\nscope = \"task\"\nassert = 'named'\n")
            .unwrap()
            .commits
            .has_task_rules()
    );
}

/// The default severity is `error`, so a rule that leaves it out refuses the
/// check. `warn` is the opt-in that makes a rule advisory.
#[test]
fn a_rule_with_no_severity_reports_at_error_and_warn_is_advisory() {
    let ready = "[[commits.rules]]\nname = \"n\"\nassert = 'refs.len() > 0'\n";
    let defaulted = parse_config(ready).unwrap();
    let breaches = check_commit(&record(&[], false), None, &defaulted);
    assert_eq!(breaches[0].severity, Severity::Error);

    let advisory = parse_config(&format!("{ready}severity = \"warn\"\n")).unwrap();
    let breaches = check_commit(&record(&[], false), None, &advisory);
    assert_eq!(breaches[0].severity, Severity::Warn);
}

#[test]
fn a_breach_carries_the_label_message_and_severity() {
    let config = parse_config(RULE).unwrap();
    let breaches = check_commit(&record(&[], false), None, &config);
    assert_eq!(breaches.len(), 1);
    assert_eq!(breaches[0].label, "commits.rules.name-task-in-refs-trailer");
    assert_eq!(breaches[0].message, "name it");
    assert_eq!(breaches[0].severity, Severity::Error);
}

#[test]
fn a_rule_holds_or_is_gated_out() {
    let config = parse_config(RULE).unwrap();
    assert!(check_commit(&record(&["parser"], false), None, &config).is_empty());
    assert!(check_commit(&record(&[], true), None, &config).is_empty());
}

#[test]
fn with_no_message_the_breach_names_the_assertion() {
    let config = parse_config("[[commits.rules]]\nassert = 'refs.len() > 0'\n").unwrap();
    let breaches = check_commit(&record(&[], false), None, &config);
    assert_eq!(breaches[0].label, "commits.rules[0]");
    assert_eq!(breaches[0].message, "must satisfy `refs.len() > 0`");
}

#[test]
fn validation_names_each_unusable_expression() {
    let config = parse_config(
        "[commits]\ntrailer = \" \"\n\n\
         [[commits.rules]]\nname = \"a\"\nassert = 'status == \"wip\"'\nwhen = 'files.any('\n\n\
         [[commits.rules]]\nname = \"a\"\nassert = 'refs.len() > 0'\n",
    )
    .unwrap();
    let problems = config.validate().unwrap_err();
    assert!(problems.contains("commits.trailer"), "{problems}");
    assert!(problems.contains("commits.rules[0].assert"), "{problems}");
    assert!(problems.contains("commits.rules[0].when"), "{problems}");
    assert!(
        problems.contains("commits.rules[1]: duplicate name 'a'"),
        "{problems}"
    );
}

#[test]
fn a_rule_needs_an_assertion() {
    assert!(parse_config("[[commits.rules]]\nname = \"a\"\n").is_err());
}

#[test]
fn a_rule_calling_worktree_or_changed_reads_the_working_tree() {
    let config = parse_config(
        "[[commits.rules]]\nscope = \"task\"\nwhen = 'worktree(status.name) != staged(status.name)'\n\
         assert = 'refs.len() == 0'\n\
         [[commits.rules]]\nscope = \"task\"\nassert = 'staged(changed(\"staged\") == 0)'\n\
         [[commits.rules]]\nscope = \"task\"\nwhen = 'into(\"done\")'\nassert = 'named'\n",
    )
    .unwrap();
    let reads: Vec<bool> = config
        .commits
        .rules
        .iter()
        .map(super::CommitRuleSpec::reads_worktree)
        .collect();
    assert_eq!(reads, [true, true, false]);
}

#[test]
fn an_unknown_path_set_in_a_commit_rule_carries_the_nearest_dict() {
    let config = parse_config(
        "[dicts.verbs]\nvalues = [\"add\"]\n\n\
         [[commits.rules]]\nassert = 'count_paths(files, \"@verb\") > 0'\n",
    )
    .unwrap();
    let problems = config.validate().unwrap_err();
    let unknown = problems
        .unknown
        .clone()
        .expect("the problem carries the dicts");
    assert_eq!(unknown.nearest.as_deref(), Some("@verbs"));
}

#[test]
fn a_tip_rule_is_not_a_task_rule_and_is_skipped_per_commit() {
    let config =
        parse_config("[[commits.rules]]\nscope = \"tip\"\nassert = 'status.name != \"wip\"'\n")
            .unwrap();
    assert!(!config.commits.has_task_rules());
    assert!(check_commit(&record(&["parser"], false), None, &config).is_empty());
}

#[test]
fn a_tip_rule_reads_task_fields_and_is_dry_run_at_load() {
    parse_config("[[commits.rules]]\nscope = \"tip\"\nassert = 'status.name == \"wip\"'\n")
        .unwrap()
        .validate()
        .unwrap();
    let problems =
        parse_config("[[commits.rules]]\nscope = \"tip\"\nassert = 'no_such_field == 1'\n")
            .unwrap()
            .validate()
            .unwrap_err();
    assert!(problems.contains("commits.rules[0].assert"), "{problems}");
}

#[test]
fn external_refs_load_and_are_validated() {
    let config = parse_config("[commits]\nexternal-refs = [\"^r#[0-9]+$\"]\n").unwrap();
    assert_eq!(config.commits.external_refs, ["^r#[0-9]+$"]);
    config.validate().unwrap();

    let bad = parse_config("[commits]\nexternal-refs = [\"^(r#\"]\n").unwrap();
    let problems = bad.validate().unwrap_err();
    assert!(problems.contains("commits.external-refs[0]"), "{problems}");
    assert!(problems.contains("invalid regex"), "{problems}");
}
