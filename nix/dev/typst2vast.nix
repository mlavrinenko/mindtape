# `typst2vast` is Vale's Typst reader: it parses a document with the Typst
# compiler's own syntax tree and emits the HTML Vale lints. No package carries
# it, and Vale looks it up on PATH by name, so the dev shell builds it from the
# pinned source. Upstream targets the 0.13 syntax tree.
{
  lib,
  rustPlatform,
  fetchFromGitHub,
}:
rustPlatform.buildRustPackage {
  pname = "typst2vast";
  version = "0.1.0";

  src = fetchFromGitHub {
    owner = "jdkato";
    repo = "typst2vast";
    rev = "e7c051015f76c987aa7f08598a7aea15be895a00";
    hash = "sha256-ifgUVUdrA9vihj4s0d44VkY/4i3YxXMek4KSZJrMvkY=";
  };

  cargoLock.lockFile = ./typst2vast.lock;
  postPatch = ''
    cp ${./typst2vast.lock} Cargo.lock
    substituteInPlace Cargo.toml --replace-fail 'typst-syntax = "0.13"' 'typst-syntax = "=0.15.1"'
    substituteInPlace src/lib.rs --replace-fail '.text()' '.leaf_text()'
  '';

  meta = {
    description = "Convert Typst to HTML for Vale, parsing without evaluating";
    homepage = "https://github.com/jdkato/typst2vast";
    license = lib.licenses.mit;
    mainProgram = "typst2vast";
  };
}
