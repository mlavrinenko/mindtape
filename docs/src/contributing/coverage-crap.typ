// docs/src/contributing/coverage-crap.typ renders
// docs/contributing/coverage-crap.md through docs/generate-md.sh (typlite;
// docs/src/lib.typ lists the constraints).
//
// The 90% line floor, the 88% per-file floor and the CRAP threshold of 30 live
// in .just/scripts/cover.sh and .just/scripts/crap.sh. No generated fact
// carries them, so this page is the one place that states them.
#import "../lib.typ": doc-title, just

#metadata((
  output: "docs/contributing/coverage-crap.md",
)) <mindtape-md>

#doc-title[Coverage and CRAP]

Why #just.cover() and #just.crap-check() work the way they do. Read this before you
change either recipe's flags.

= Coverage

#just.cover() runs the suite under `cargo-llvm-cov` in the last stage of
#just.check(), after every other gate passed. llvm-cov merges the profile of
every process, so the end-to-end tests that spawn `mt` count toward the
command code they run. The recipe writes `target/coverage/lcov.info` for
#just.crap-check() and fails below 90% of lines. The recipe excludes `main.rs`,
so keep it thin.

The workspace total can stay green while one file's coverage drops. The
recipe also gates each production file. It fails a file below 88% line
coverage that has 5 or more uncovered lines, and names it with its percentage
and its unreached line count. Test files don't count as production. The recipe
reads each record's `LF` and `LH` from the lcov. It doesn't read
`cargo llvm-cov report --json`, whose summary counts a line once per compiled
copy of the `mt` crate and shows a fully covered file at 75%.

88% is about 1.5 standard deviations below the per-file mean (95.97%, sd 5.32
over 125 files when measured). That flags the files far below the mean, while a
file a point or two under the average passes. The 5-line minimum keeps a small
file out of the gate when 3 lines of tty or stdio wiring lower its percentage.
The fix is a test. If a test can't reach the lines, add the file to `ignore` in
`.just/scripts/cover.sh` with the reason beside it.

= Changed lines

#just.cover() also gates the lines changed since `main`. `diff-cover` reads the
same lcov and fails when any added or edited line lacks coverage, so a branch
cannot sit above both absolute floors while its new guards go untested. The
diff runs from `git merge-base main HEAD`, the commit the branch forked from,
not from `main`'s tip. A branch cut before `main` advanced then reports only
its own lines. The lines `main` landed stay out of the diff. It is a plain
`git diff` from that commit, not `main...HEAD`, so staged and working-tree
lines count too. On `main` the merge base is `HEAD`, the diff is empty and the
check is inert. A checkout without the ref, or one whose history stops short of
the fork point, skips it with a note. Set `MINDTAPE_COVER_BASE` to compare
against another ref.

`.config/nextest.toml` sets the output level, because
`cargo llvm-cov nextest` accepts `--status-level fail` and ignores it. With
the flag alone, a green run prints one `PASS` line per test, over 2000 lines.
#just.test() and #just.cover() both read the profile, so they print the same
way.

= Why cover starts clean

#just.cover() starts with `cargo llvm-cov clean --workspace`. Every run then
pays for a full instrumented rebuild of about a minute. Without the clean,
`report` merges every profile left since the last `cargo clean`, from other
feature sets and other commits. It then reports coverage the current source
can't produce. cargo-llvm-cov documents the clean as the precondition for
merging runs.

Inflated coverage hides the functions #just.crap-check() and the sweep's
undertested arm look for. Measured here, a session's leftover profiles put a
function that no test can call at 84% covered. A baseline minted from such an
lcov fails dozens of functions on the next clean run. Don't remove the clean
to save time.

= The score threshold

#just.crap-check() runs after #just.cover() over the same `lcov.info`, in the same
CI job. CRAP is `CC² × uncovered³ + CC`, and the gate fails a function that
scores above 30. It refuses an lcov older than any source file, so run
#just.cover() first.

It skips test modules (`*_tests.rs`, `tests.rs` and
ejectest's `*_tests_*.rs` and `tests_*.rs`). llvm-cov doesn't emit coverage for
them, so they'd score as undertested production code.
`.just/scripts/crap.sh` lists every exclude and the reason for its `**/…`
spelling.

Above about 90% coverage the cubed term vanishes, and a function scores its
own cyclomatic complexity. This makes a flat dispatcher score near the
threshold. If you add an arm to one, cover it in the same change.

The threshold does not catch every regression. #just.crap-check() also
compares every function against `.config/crap-baseline.json`, a committed
score per function, and fails any function whose score rose. A rise means
complexity went up or coverage went down, at any score. That catches a
complex, undertested function that scores well under 30. It also fails a
function the baseline doesn't list, and names it. Otherwise a new function
stays unchecked until someone re-mints. That mint buries one real rise among
every function added since.

When you add a function or add complexity on purpose, run
#just.crap-baseline() in the same commit to record the new score beside the
reason for it.
#link("docs/contributing/crap-baseline.md")[docs/contributing/crap-baseline.md]
covers the baseline file.

= Baseline orphans

A baseline outlives the code it scored. Deleting a source file leaves its
functions in `.config/crap-baseline.json`. Every gate still passes, because
cargo-crap never reports a function the tree lacks.
#just.crap-baseline-check() reads the git index and fails each entry whose
`file` is not tracked. The refusal lists the file and
#just.crap-baseline("--prune"), which drops those entries without a coverage
run and keeps the committed order. The mint drops them too, so a delete
followed by a re-mint cannot put one back. The matchers carry a positive
control. A fixture holding one tracked file and one absent file must trip the
same matcher, because a filter that finds nothing looks exactly like a clean
baseline.

The jscpd baselines collect the same dead metadata. A dry fingerprint that a
fresh run does not produce explains a clone the current tree does not show. A
repeats reason whose group the current report does not select is dead
metadata, because the gate does not weigh that group. #just.lint-dry()
rewrites a copy of the baseline in its one scan, so it sees both directions.
A fingerprint the scan adds is a new clone and fails. A committed fingerprint
the scan does not produce is stale and fails with #just.lint-dry-baseline()
as the repair. That recipe rewrites the baseline and drops the reasons of the
fingerprints it drops. #just.lint-repeats() fails a reason whose group the
report does not select. #just.lint-repeats-baseline() prunes those reasons.

= The staleness check

A function in a file written after the lcov has no coverage record. With
`--missing` at its default, `pessimistic`, it scores as 0% covered. On a
10-day-old lcov, that default gave 28 failures, 27 of them false. A gate that
reports false failures is worse than none, so #just.crap-check() refuses a
stale lcov and names the recipe that refreshes it. Stale means a source is
newer than the lcov, and #just.cover() is not fresh for its content. A checkout
or rebase that leaves the bytes alone does not make the lcov stale.

= The sweep's checks

A CRAP band below 30 would flag the wrong functions. Of the 15 functions here
that score from 15 to 30, 11 are at least 90% covered. Of the 16 that are
complex and undertested, 12 score below 15. So #just.advisory-ask-refactoring() has no
CRAP arm.

= Why both run in every check

#just.check() runs #just.cover() and then #just.crap-check() as its last stage.
The pre-commit hook then refuses a commit whose coverage or CRAP score was never
measured. A CRAP gate that skipped on a stale lcov would skip on nearly every
commit that changes code, and the baseline would drift unseen. The stage
costs an instrumented clean rebuild, about two minutes, and runs only after
the faster stages pass.

= Tool sources

`nix/dev/shell.nix` takes cargo-crap from the standalone
#link("https://github.com/mlavrinenko/cargo-crap-nix")[cargo-crap-nix] flake
and supplies the LLVM tools `cargo-llvm-cov` needs.
