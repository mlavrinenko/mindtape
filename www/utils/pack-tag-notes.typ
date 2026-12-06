// What each tag a built-in pack reads means, keyed by the tag's spelling. The
// /require-a-task-shape/ page reads the tag list from
// www/generated/pack-tags.json, which www/generate-facts.sh slices off
// `mt _cli --json`'s `pack_tags`, itself `pack_tags()` in
// crates/mindtape/src/config/pack_registry.rs walking every embedded pack's
// `when` and `assert`. This dictionary holds only the meaning the pack's
// expression can't state. `just docs::facts` fails on a tag in that list with
// no entry here, and the page fails to build on the same gap.

#let pack-tag-notes = (
  "stateful": [The change keeps state. The task has one Rollback section saying how to undo it.],
  "stateless": [The change doesn't keep state. The task has no Rollback.],
  "no-repro": [The `AS-IS` has no runnable repro. The tag waives the fenced block.],
  "no-ui-ux": [The `TO-BE` has no screen or output to show. The tag waives the fenced example.],
  "gating": [The task proposes config or API surface, so `TO-BE` shows the shape in a fenced block.],
  "tweak": [A tweak is a change too small to plan, filed done in the commit that makes it.],
)
