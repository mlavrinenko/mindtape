#![allow(clippy::unwrap_used)]

use std::cell::{Cell, RefCell};

use super::*;

fn argv(line: &str) -> Vec<String> {
    line.split_whitespace().map(ToOwned::to_owned).collect()
}

#[test]
fn the_walk_stops_at_the_first_pid_it_cannot_read() {
    let seen = RefCell::new(Vec::new());
    let chain = ancestry(|pid| {
        seen.borrow_mut().push(pid);
        (seen.borrow().len() < 3).then(|| (pid + 1, argv(&format!("p{pid}"))))
    });
    let own = std::process::id();
    assert_eq!(seen.into_inner(), [own, own + 1, own + 2]);
    assert_eq!(
        chain,
        [argv(&format!("p{own}")), argv(&format!("p{}", own + 1))],
        "the walk follows each parent link and keeps the argv it read"
    );
}

#[test]
fn the_walk_stops_at_the_depth_bound() {
    let calls = Cell::new(0);
    let chain = ancestry(|pid| {
        calls.set(calls.get() + 1);
        Some((pid + 1, argv(&format!("p{pid}"))))
    });
    assert_eq!(chain.len(), MAX_DEPTH);
    assert_eq!(calls.get(), MAX_DEPTH, "the walk reads no further");
}

#[test]
fn the_nearest_git_commit_decides() {
    let chain = [
        argv("mt check"),
        argv("sh .git/hooks/commit-msg x"),
        argv("git commit --amend --no-edit"),
    ];
    assert!(is_amend(&chain));
}

#[test]
fn a_plain_commit_is_not_an_amend() {
    let chain = [
        argv("mt check"),
        argv("/usr/bin/git -C d commit -m x"),
        argv("git commit --amend"),
    ];
    assert!(!is_amend(&chain), "the nearer commit has no --amend");
}

#[test]
fn a_git_process_that_is_not_a_commit_is_skipped() {
    let chain = [argv("git log --amend"), argv("bash")];
    assert!(!is_amend(&chain));
    assert!(!is_amend(&[]));
}

#[test]
fn a_program_that_is_not_git_is_not_a_commit() {
    assert!(!is_amend(&[argv("mygit commit --amend")]));
    assert!(is_amend(&[argv(r"C:\Git\git.exe commit --amend")]));
}

#[test]
fn a_flag_only_matches_exactly() {
    assert!(!is_amend(&[argv("git commit --amend-x")]));
}

#[test]
fn this_process_has_a_readable_parent() {
    assert!(process(std::process::id()).is_some() || !Path::new("/proc/self").exists());
}

#[cfg(unix)]
#[test]
fn the_parent_pid_is_read_from_proc_and_from_ps() {
    let own = std::process::id();
    let parent = std::os::unix::process::parent_id();
    if Path::new("/proc/self/stat").exists() {
        let (read, argv) = from_proc(own).unwrap();
        assert_eq!(read, parent);
        assert!(!argv.is_empty());
    }
    // `ps` may be missing from a sandbox; where it is installed it must agree.
    if Command::new("ps").arg("-p").arg("1").output().is_ok() {
        let (read, argv) = from_ps(own).unwrap();
        assert_eq!(read, parent);
        assert!(!argv.is_empty());
    }
}
