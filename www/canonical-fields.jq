# www/canonical-fields.jq: the fields of one `mt ls --json` task record, off the
# newest committed `task` schema.
#
# /schema/ builds its field table from this fact, so a field added to
# `CanonicalTask` reaches the page without anyone retyping the table. The page
# reads each row's note and kind from www/utils/canonical-field-notes.typ, and
# `docs::facts` fails when the two key sets differ.
#
# `read_only` is the schema's own `(read-only)` marker, which the Rust doc
# comment carries. It covers most computed fields but not `file` or
# `collector_problems`, so the page states the kind rather than parsing it out
# of a description. The marker is here for a reader who wants to know what the
# schema says, not as the page's source of truth.
#
# A field whose `type` is a list, such as `["string", "null"]`, joins on `|`.
# A field with no `type` at all is an object, which is how the schema spells a
# record.

.properties
| to_entries
| map({
    name: .key,
    type: (
      .value.type // "object"
      | if type == "array" then join("|") else . end
    ),
    read_only: ((.value.description // "") | test("\\(read-only"))
  })
