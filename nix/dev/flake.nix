# The dev shell's own inputs. The root flake's `dev` partition reads them
# through flake-parts, so they live in this lock and never in the root one,
# which every flake that takes Mindtape as an input copies. Nothing here is
# built from this flake: update an input with
# `nix flake update --flake ./nix/dev <input>`.
{
  inputs = {
    # Memoized command runner. `mt flip` into a terminal status gates on
    # `mmz --is-fresh --tag gate`, which asserts every gate-tagged rule in
    # .mmz/config.yaml already passed against this worktree instead of
    # running any of them again.
    mmz.url = "github:mlavrinenko/mmz";
    # Newer than the root toolchain: Typst and its editor tools, worktrunk,
    # Vale's Go compiler and tombi >= 1.5 for per-schema format rules.
    nixpkgs-tombi.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    # Project tools, pinned at their own flakes rather than shared through qahq.
    canibump.url = "github:mlavrinenko/canibump";
    ejectest.url = "github:mlavrinenko/ejectest";
    # This revision still accepts the repo's `limits` config schema.
    linecop.url = "github:mlavrinenko/linecop/0e3a45c7b7a253b3cbad03a8a74a73b068401320";
    outdatty.url = "github:mlavrinenko/outdatty";
    jscpd.url = "github:kucherenko/jscpd/v5.4.3";
    # Keep cargo-crap-nix's own nixpkgs pin so the published cache matches.
    cargo-crap-nix.url = "github:mlavrinenko/cargo-crap-nix";
    # Typst-native static site generator that builds the docs under www/.
    tola.url = "github:tola-rs/tola-ssg/v0.8.3";
    # Vale rules. `vale-styles.nix` builds the style from these revisions, so
    # the root lock stays free of a prose gate only the dev shell reads.
    vale-ai-tells = {
      url = "github:tbhb/vale-ai-tells/v1.37.0";
      flake = false;
    };
    vale-google = {
      url = "github:vale-cli/Google/v0.7.2";
      flake = false;
    };
    vale-microsoft = {
      url = "github:vale-cli/Microsoft/v0.15.2";
      flake = false;
    };
    vale-write-good = {
      url = "github:vale-cli/write-good/v0.4.1";
      flake = false;
    };
  };

  outputs = _: { };
}
