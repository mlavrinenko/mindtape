# www/filter-fields.jq — merge the core filter-field registry with the fields
# a project declares, for www/generated/filter-fields.json.
#
# Input 0 is www/generated/cli.json (`mt _cli --json`), whose `fields` array
# is the core registry from `FIELDS` in crates/mindtape/src/model/fields.rs,
# each marked with whether `is_sort_field` in sort.rs accepts it.
#
# Input 1 is www/generated/config-resolved.json (`mt config show --resolved
# --json`), whose `config.tasks.fields` maps every declaration (`kind` and each
# `x-<ns>` slot) to its declared JSON Schema type. A declared root sorts when
# `leaf_sorts` in sort.rs says so: its declared type is a scalar or a list,
# never a record or a union whose root is neither. The type arrives as Shape
# serializes it, a scalar shorthand string or a schema object carrying `type`.
# `kind` is the case that closed: it sorted, while the page read only the core
# registry and called it filter-only.
#
# A declared name reaches this merge whether or not a note names it, so a
# future core entry with the same name must not shadow it. The check below
# fails if one ever goes missing, rather than letting the page silently call a
# declared field filter-only again.
def schema_type_sorts:
  if type == "string" then . != "object" and . != "null"
  elif type == "array" then
    any(.[]; type == "string" and . != "null" and . != "object")
  else false
  end;
def declared_sorts:
  .type
  | if type == "string" then schema_type_sorts
    elif type == "object" and has("type") then .type | schema_type_sorts
    elif type == "array" then schema_type_sorts
    else false
    end;
(.[0].fields) as $core
| (.[1].config.tasks.fields) as $fields
| ($fields | keys) as $declared
| ($core | map(.name)) as $names
| {
    fields: (
      $core
      + [
          $declared[]
          | select(. as $name | $names | index($name) | not)
          | . as $name
          | {name: $name, sortable: ($fields[$name] | declared_sorts)}
        ]
    ),
  }
| ($declared - (.fields | map(.name))) as $missing
| if ($missing | length) > 0 then
    error("filter-fields.jq: [tasks.fields] names missing from the registry: "
      + ($missing | join(", ")))
  else
    .
  end
