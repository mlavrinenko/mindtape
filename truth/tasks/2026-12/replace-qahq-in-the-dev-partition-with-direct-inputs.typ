#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Replace qahq in the dev partition with direct inputs",
  x-kind: "dev",
  x-assignee: "agent",
  tags: ("tooling", "stateless"),
  links: (),
  status: proposed(2026, 12, 17),
)

== AS-IS

The dev partition and CI still route their lint tools and binary cache through qahq.

+ Read `nix/dev/flake.nix`, `nix/dev/shell.nix` and `nix/dev/flake.lock`.
+ 🔴 The dev partition takes `cargo-crap`, `canibump`, `jscpd`, `ejectest`, `linecop` and `outdatty` through `inputs.qahq`, and the lock holds 151 nodes.
+ Read `flake.nix` and its `packages.default`.
+ 🔴 `src = ./.` copies `truth/`, `docs/` and `www/` into every naersk build, and a task edit changes the derivation hash.
+ Read `.github/workflows/ci.yml`.
+ 🔴 The inline `cachix-action` steps push to `mlavrinenko` with `extraPullNames: qahq`, and CI uses them in place of the reusable `default` cache workflow on `main`.
+ The migration needs a published `cargo-crap-nix` flake and the `v1` tag of `mlavrinenko/.github`.

== TO-BE

- 🟢 The existing `dev` partition takes `canibump`, `ejectest`, `linecop`, `outdatty`, `jscpd` and `cargo-crap-nix` (once it publishes a flake) from their own flakes, and `nix/dev/shell.nix` reads each package from its direct input.
- 🟢 `nix/dev/flake.lock` keeps only those direct inputs and drops `qahq` and its nested copies.
- 🟢 `packages.default` builds from a filtered naersk source that keeps `Cargo.toml`, `Cargo.lock`, `crates/` and `lib/`. A task edit keeps the same derivation hash.
- 🟢 CI calls `mlavrinenko/.github/.github/workflows/nix-cache.yml@v1` on pushes to `main`, passes `CACHIX_AUTH_TOKEN`, and publishes `default` to the `mlavrinenko` cache.
- 🟢 `just check`, `just nix-build` and `just smoke-flake` pass. The adopter lock gains only the four root inputs.
- 🟢 After the first `main` run, a fresh build of the published flake substitutes `mt` from `mlavrinenko.cachix.org`, and that cache holds the `default` store path.

== Changes

- `nix/dev/flake.nix`: remove `qahq`. Add direct inputs for `canibump`, `ejectest`, `linecop`, `outdatty`, `jscpd` and `cargo-crap-nix` once it publishes a flake. Give each tool with a `qahq` input `inputs.qahq.follows = ""` and keep its own `nixpkgs` pin to match its cached build.
- `nix/dev/shell.nix`: read every tool package from its direct input and drop the `inputs.qahq` references.
- `nix/dev/flake.lock`: run `nix flake update --flake ./nix/dev`. The result drops `qahq` and its nested copies.
- `flake.nix`: set the naersk `src` to a filtered tree with `Cargo.toml`, `Cargo.lock`, `crates/` and `lib/`. Keep `packages.default` building `mt` from the workspace.
- `.github/workflows/ci.yml`: call `mlavrinenko/.github/.github/workflows/nix-cache.yml@v1` on pushes to `main` with the `CACHIX_AUTH_TOKEN` secret and the `mlavrinenko` cache for `default`. Drop `extraPullNames: qahq` and the inline cache push setup.
- `docs/src/contributing/coverage-crap.typ`: replace the qahq sentence with the `cargo-crap-nix` source, then regenerate `docs/contributing/coverage-crap.md` with `just docs md`.

== Out of scope

- Removing the `qahq` repository or changing its README and CI.
- Cache workflows in `canibump`, `ejectest`, `linecop`, `outdatty`, `mmz` and `cargo-crap-nix`.
- Moving `mmz`, `tola`, `nixpkgs-tombi` or the Vale inputs.
- Publishing from pull requests or tags, and the release workflow.
