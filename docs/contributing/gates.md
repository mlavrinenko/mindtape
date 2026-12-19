<!-- Generated from docs/src/contributing/gates.typ by `just docs md`. Do not edit; edit the source. -->

# Quality gates

The rules you follow are in CONTRIBUTING.md.

## How check runs

`just check` runs its gates in three stages, in order, and stops at the first stage with a failing gate. The fast stage builds nothing, so you see a lint error in seconds. The build stage contains every gate that builds or runs `mt`, and they share one build. The last stage runs `just cover` and then `just crap check`, because coverage pays for an instrumented clean rebuild. Within a stage the gates run in parallel. Name stages to run only those, such as `just check fast build`. CI does that to run `cover` in a job of its own, because it doesn’t share a build with the other two. To see the gates, ask `just` and mmz rather than a doc:

Run `just` with `--show _check-stages` for the stage recipes in order, `--show _check-fast` or `--show _check-build` for the gates in one stage, and `--list --list-submodules` for every listed gate under `[gate]`. `mmz --status --tag gate` says which cached gates are fresh, stale or failed.

Each arm but the schema compatibility gate is `just mmz <gate>`, which runs `mmz just <gate>`, so mmz caches each gate under the recipe’s name. mmz skips an arm whose declared inputs haven’t changed since its last pass. `.mmz/config.yaml` declares the inputs, and tags a rule `gate` when its own writes cannot stale its record. Then `mmz --is-fresh --tag gate` asserts that every tagged rule passed against the current tree, without running any of them. The pre-commit hook asserts it, and so does `mt flip` into a terminal status, through an `[[on.flip]]` hook. Two arms, `just docs vale-tasks` and `just mt-check`, carry no tag, and “Inputs a plain glob can’t name” below says why. Every flip refreshes both, through the same hook’s `after` phase, and the commit that follows finds their records fresh. `just meta gate-drift` fails when a tagged rule’s recipe sits outside every `just check` arm. The tag then promises a freshness check that never runs.

A passing `just check` prints one line, such as `check: <n> gates passed (<ran> run, <cached> cached)`. An agent reads the output once the run ends, and every line costs it context. For a reader that only sees the final output, a gate’s progress lines and clean-tree report stay out of the pass summary. A failing run prints the full log of each failed gate, then a verdict naming them, such as `check: 1 of <n> gates failed: just clippy`, and exits non-zero. The verdict ends with `(10 not run)` when a red stage stopped the run before later stages.

`.just/scripts/mmz-arm.sh` does the capture once for every mmz arm, so no tool needs a quiet flag. The uncached schema arm writes the same log and status itself. It writes each arm’s output to `target/check/<gate>.log`, and the log stays there after a pass. A cache hit doesn’t print anything (`on_hit: ""` in `.mmz/config.yaml`). The arm counts itself as run or cached from the `skipped` or `ran` mmz writes to the file `MMZ_REPORT` names. Outside `just check`, `just mmz <gate>` streams its output. `just test <filter>` runs outside mmz, so a filtered run never records a pass for the full suite.

Every rule reads the `gates-meta` scope, which includes every justfile, so a justfile edit re-runs every arm. `outdatty::check` reads every file `.config/outdatty.yaml` lists. `just meta script-scope` fails naming a listed file that its scopes miss.

### Inputs a plain glob can’t name

`just crap check` reads `target/coverage/lcov.info`, which git ignores. mmz drops ignored paths from a scope, so the `lcov` scope sets `gitignore: false`. With the lcov in its inputs, the arm re-runs when `just cover` writes a new one.

`just lint secrets` scans the tree, but no gate-tagged rule may name `truth/tasks/**`. `mt flip` writes the task file it gates, so such an input would make the rule stale in the middle of the flip. So the `secrets-tree` scope is `**` with `exclude: ["truth/tasks"]`. The scan still reads the task files. A change to one doesn’t re-run the arm.

`just docs vale-tasks` and `just mt-check` select `truth/tasks/**` and carry no `gate` tag. `just mt-check` also selects the shared `truth/*.typ` modules. They are the arms whose inputs include task files. `just check` runs both, so a task body with a shouted word, an em dash, or a broken structure fails the build. The close predicate, `mmz --is-fresh --tag gate`, skips both. `mt flip` stamps the status into the files the arms read. A tagged record would go stale on the flip that writes it, and the close gate could never pass. So the flip refreshes them itself: the `refresh-the-task-arms` hook in `.mindtape/config.toml` runs both arms in its `after` phase, once the batch has landed, whatever the status. The flip then records the arms’ verdicts, and the commit that follows finds both records fresh.

### Baselines outlive their code

The CRAP and jscpd baselines name files and clones the tree can lose. Deleting a source file leaves `.config/crap-baseline.json` scoring its functions. cargo-crap never reports a function the tree lacks, and every gate stays green over the entry. `just crap baseline-check` reads the git index and fails an entry whose `file` is not tracked. The refusal lists the file and `just crap baseline --prune`. `rust` is an input because a deletion changes the tracked file set. Without the scope, mmz would serve the pass it recorded before the deletion.

The jscpd side has the same orphan. `just lint dry` rewrites a copy of `.config/jscpd-baseline.json` in its one scan and compares it with the committed file. A fingerprint the scan adds is a new clone and fails. A committed fingerprint the scan does not produce is stale and fails with `just lint dry-baseline` as the repair, which prunes the fingerprint and its reason. `just lint repeats` fails a reason whose group the current report does not select. `just lint repeats-baseline` prunes those reasons. [docs/contributing/coverage-crap.md](docs/contributing/coverage-crap.md) argues the CRAP half.

### The schema compatibility gate

The schema arm is the one gate with no mmz record. It reads a git ref, which mmz cannot hash. The build stage calls the private recipe directly, in parallel with the arms beside it. The listed gates omit it, and `mmz --status` has no record. The `_check-build` recipe names it. The script runs its control fixtures first, then `./target/debug/mt schema --check`, then compares every `schema/output/<name>/<version>.schema.json` in the tree with the same path at the base ref. The local base is `HEAD`, so a run before a commit sees the edit that commit would land. A committed local edit passes that check. The pre-commit hook does not refresh this arm. CI passes a pull request’s merge base in `SCHEMA_COMPAT_BASE`. A push passes its range start, and a branch with neither passes the pushed commit. The same variable names another base for a local run.

A version marks a breaking change. An edit in place passes when it is compatible: an added optional property, an added enum value or a widened type. It fails when it removes a property or an enum value, or narrows a type. It also fails when it adds a required property, a combinator or an unknown validation keyword, tightens a bound, or adds or replaces a `format` or `pattern`. A `multipleOf` may shrink only to a divisor. A breaking edit adds `<name>/<version + 1>.schema.json` and leaves the old file untouched, so an old `$schema` URL still resolves to the shape it named. The gate fails a new version whose change is compatible, because that change belongs in the current file.

`.just/scripts/schema-compat.jq` owns the comparison. It resolves `$ref` through `$defs` with a visited set, applies siblings beside a reference, and reads every non-annotation keyword. It compares a new version with the highest version at the base ref. A finding prints the file and the first breaking key:

A finding gives the file and the first breaking key, as in `schema-compat: ls/1 lost property `kind`; bump the version and leave ls/1`.

### Arms must not read what another arm writes

The arms share one working tree. If an arm reads files another arm writes, it has to stay out of them or take the writer’s lock.

- `www/generate.sh` deletes and recreates `www/generated/` on every run. Every reader and writer of that directory holds the `target/www-generated.lock` flock for its whole run. The readers regenerate through `mmz just docs::gen` inside that lock. The generator runs once per tree.
- `just docs pages-fixture` copies `www/` into a temporary replica. It skips `public/` and `.tola/`, which the `just docs check` arm writes, and regenerates `www/generated/` inside the lock.
- `just lint secrets` derives a gitleaks allowlist from the paths git ignores. The scan skips `www/generated/` and `www/.tola/`. gitleaks still stats the skipped directory itself, and the scan holds the lock too. `.just/scripts/check-secrets.sh` has the measurements.
- mmz hashes a rule’s inputs before it runs the rule, and aborts with exit 8 if a file vanishes during the hash. So `www/.gitignore` ignores the temporary files the favicon conversion writes, and both mmz and the gitleaks bound read that file.

### One mt binary, one feature set

The `just test` arm runs `target/debug/mt` (`CARGO_BIN_EXE_mt`), and every arm that needs `mt` builds it. `mindtape-cli`’s dev-dependencies turn on the `test-support` features of `mindtape` and `swhid-mint`. So `cargo test --no-run` and a plain `cargo build -p mindtape-cli` build two different binaries for the same path. Cargo hard-links the newest build to `target/debug/mt`, and the swap deletes the file for about 85 ms. A test that spawns `mt` in that window fails with `No such file or directory`.

So every arm that builds `mt` runs `cargo build -p mindtape-cli --tests`, which builds the same binary as the test arm. `just check-examples` builds that way and runs `./target/debug/mt`, because `cargo run` takes no `--tests`. A build with other features writes to another target directory. `just build-mt` does that with `target/mt-dev`.

`just mt-check` runs `./target/debug/mt check`, so the task gate and the test arm share one binary.

When the build stage passes, `just check` ends with `just build-mt`. That is the binary `.githooks/commit-msg` runs. A full green check leaves the commit-msg hook’s `mt` warm, and a commit compiles nothing. It is not a gate: cargo’s own fingerprints decide whether it compiles.

`just meta gate-drift` fails naming file and line on any build of `mindtape-cli` that a `just check` arm reaches without `--tests` or a flag that writes elsewhere.

### One scope per script

`.mmz/config.yaml` sets one scope per file under `.just/scripts/`. A single glob over the directory would re-run every gate when one script changed. A list covers only the scripts someone added to it. `just meta script-scope` fails on a script outside every scope, on a rule that reaches a script its inputs miss, and on a script that’s a source of no `.config/outdatty.yaml` group. Put a new script in the group of the doc that restates it, or in the source-only group when no doc does. `.just/scripts/script-scope-check.sh` explains each arm.

### The skill-drift gate

`just install all` copies each `skills/<name>` into the harness dirs. It writes a `.mindtape-source-hash` stamp into the copy: the hash of the source tree, then the absolute path of the checkout that copied it. `just skill-drift` compares the stamp with a fresh hash of `skills/<name>` only when that path is this checkout’s. A copy a sibling worktree installed belongs to that worktree, which verifies it. The gate reports the owning checkout and passes, because two worktrees editing the skill would otherwise fail each other. A copy with no stamp fails as unverified, and so does a one-line stamp from an install that doesn’t record a checkout. A harness dir with no copy stays quiet.

## The formatter path lists

`just fmt` and `just fmt-check` read one list per formatter from the `Justfile`, so a path you add there reaches both. `just meta gate-drift` fails when `TOML_FMT_PATHS` misses a TOML file git lists.

- `JUST_FMT_PATHS`: `.just/*.just`
- `TOML_FMT_PATHS`: `.config/canibump.toml`, `.config/gitleaks.toml`, `.config/mutants.toml`, `.config/nextest.toml`, `.config/release.toml`, `.config/tombi.toml`, `.config/wt.toml`, `.mindtape/actors.toml`, `.mindtape/config.toml`, `Cargo.toml`, `clippy.toml`, `crates/mindtape-cli/Cargo.toml`, `crates/mindtape-cli/src/cmd/init/axes/headers_spec.toml`, `crates/mindtape-cli/src/cmd/init/axes/workflow_flow.toml`, `crates/mindtape-cli/src/cmd/init/axes/workflow_gated.toml`, `crates/mindtape-cli/src/cmd/init/axes/workflow_personal.toml`, `crates/mindtape-cli/src/cmd/init/axes/workflow_todo_done.toml`, `crates/mindtape-cli/src/cmd/init/presets/flow/config.toml`, `crates/mindtape-cli/src/cmd/init/presets/gated/config.toml`, `crates/mindtape-cli/src/cmd/init/presets/personal/config.toml`, `crates/mindtape-cli/src/cmd/init/presets/todo-done/config.toml`, `crates/mindtape/Cargo.toml`, `crates/mindtape/src/at/board.toml`, `crates/mindtape/src/config/defaults.toml`, `crates/mindtape/src/packs/budget.toml`, `crates/mindtape/src/packs/commits.toml`, `crates/mindtape/src/packs/dates.toml`, `crates/mindtape/src/packs/dogfood.toml`, `crates/mindtape/src/packs/eisenhower.toml`, `crates/mindtape/src/packs/flow.toml`, `crates/mindtape/src/packs/ice.toml`, `crates/mindtape/src/packs/links.toml`, `crates/mindtape/src/packs/moscow.toml`, `crates/mindtape/src/packs/rice.toml`, `crates/mindtape/src/packs/tasks.toml`, `crates/mindtape/src/packs/tweaks.toml`, `crates/mindtape/src/packs/wip-caps.toml`, `crates/mindtape/src/packs/wsjf.toml`, `examples/across-projects/.config/mindtape/at.toml`, `examples/across-projects/projects/blog/.mindtape/config.toml`, `examples/across-projects/projects/shop/.mindtape/config.toml`, `examples/api-service/.mindtape/config.toml`, `examples/derived-tags/.mindtape/config.toml`, `examples/docs-shapes/.mindtape/config.toml`, `examples/dsl/.mindtape/config.toml`, `examples/estimates/.mindtape/config.toml`, `examples/goals/.mindtape/config.toml`, `crates/mindtape/benches/fixture/config.toml`, `examples/links/.mindtape/config.toml`, `examples/minimal/.mindtape/config.toml`, `examples/named-sets/.mindtape/config.toml`, `examples/named-sets/actors.toml`, `examples/own-kind/.mindtape/config.toml`, `examples/priority/.mindtape/config.toml`, `examples/records/.mindtape/config.toml`, `examples/recurring/.mindtape/config.toml`, `examples/round-trip/.mindtape/config.toml`, `examples/rules/.mindtape/config.toml`, `examples/self-validating/.mindtape/config.toml`, `examples/statuses/.mindtape/config.toml`, `examples/task-files/.mindtape/config.toml`, `examples/typed-choice/.mindtape/config.toml`, `lib/typst.toml`, `rust-toolchain.toml`, `rustfmt.toml`, `www/tola.toml`
- `TYPST_FMT_PATHS`: `lib`, `truth`, `contrib/golden.typ`, `contrib/practice.typ`, `.mindtape/templates`, `examples/api-service/tasks`, `examples/api-service/.mindtape/templates`, `examples/estimates/.mindtape/templates`, `examples/self-validating/.mindtape/templates`, `examples/named-sets/.mindtape/templates`, `examples/derived-tags/api`, `examples/derived-tags/web`, `examples/goals`, `examples/links/tasks`, `examples/named-sets/tasks`, `examples/own-kind/tasks`, `examples/priority/tasks`, `examples/records/tasks`, `examples/recurring/tasks`, `examples/round-trip/tasks`, `examples/docs-shapes`, `examples/dsl/tasks`, `examples/task-files/tasks`, `examples/typed-choice/tasks`, `examples/typed-choice/.mindtape/templates`, `examples/across-projects/projects/blog/tasks`, `examples/across-projects/projects/shop/tasks`, `examples/lsp`, `examples/rules`, `examples/statuses/tasks`, `www/content`, `www/templates`, `www/utils`, `docs/src`

just’s `--fmt` flag alone formats the root `Justfile` and skips every `mod` file (verified on just 1.46). So each file `JUST_FMT_PATHS` matches gets its own `--justfile <file>` pass, `--fmt` in `just fmt` and `--dump` diffed against the file in `just fmt-check`, and each needs its own `set unstable := true`. `just fmt-check` lists every module that differs and fails on any one, not only the last: a bare `for` over the files keeps just the last body’s exit status. `just meta fmt-fixture` runs that check over two drifted modules and a clean one that sorts last.

## Pre-commit assertions

`.githooks/pre-commit` runs `mmz --is-fresh --tag gate`, then `.githooks/local-paths`, `typstyle --check truth`, `just mmz docs::vale-tasks` and `just mmz mt-check`. It refuses the commit when any of them fails. The last two read `truth/tasks/**`. Any flip stales them, and the flip’s `after` hook refreshes them. The hook names either one that re-ran rather than hit.

The hook also enforces a 10s wall-clock budget on itself, even when every assertion passes. A commit after a full `just check` must stay cheap: the gate records are fresh, the task-structure and task-prose records hit, and `just build-mt` ran at the end of the check. A run over budget prints each step’s time and fails, naming the step to make cheap and the task arms that re-ran. It points at `mt allow` only when the tree holds a flip, since that flip’s `after` hook should have refreshed the arms. A task write with no flip gets the advice to run `just check` again. The fix is to memoize that step or move its work into `just check`, never to raise `MINDTAPE_PRECOMMIT_BUDGET_MS`.

`.githooks/local-paths` refuses a staged file that names your `$HOME`, the checkout or the primary checkout. Such a path arrives in a pasted error or log, and it is local only to your machine, so no gate in CI can catch it. Write `<repo>`, `<worktree>` or `~` in its place. `.githooks/commit-msg` runs the same scan over the message.

`MINDTAPE_GATE_SCOPE=<reason>` skips the first assertion only. The other four still run, and `.githooks/commit-msg` refuses the commit unless its message has a matching `Gate-Scope: <reason>` trailer. So `git log` shows which commits skipped the gate. CONTRIBUTING.md says when you may use it.

A commit that stages only files under `truth/tasks/` skips the first assertion too, with no trailer. Every gate-tagged rule skips those files, and the Vale assertion reads their prose. So the freshness assertion could only fail where the gates never ran, such as a fresh `just fork` filing its task.
