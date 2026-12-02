# Structural compatibility diff for one JSON Schema.
#
# Input: --slurpfile base <old file> --slurpfile tree <new file>.
# Output: {"breaking": [{"path": [...], "what": "..."}, ...]}.
# An empty array means the edit is compatible: every instance the old schema
# accepted is still accepted, and every output the old schema described is
# still shaped the same way.
#
# `$ref` resolves into the document that contains it before the two schemas
# are compared, so an inline definition and a `$ref` to the same definition
# compare equal. Structural siblings beside `$ref` join the target in an
# `allOf`, because 2020-12 applies both. The visited set threads through every
# child, so a recursive definition reaches a canonical cycle marker instead of
# looping. Annotations are dropped from the comparison; every other keyword is
# read, so a validation keyword this file has not met still cannot hide.

# Annotation keywords carry no constraint. Removing or changing one cannot
# reject an instance the old schema accepted.
def annotation_key:
  . == "$schema"
  or . == "$id"
  or . == "$defs"
  or . == "definitions"
  or . == "$comment"
  or . == "title"
  or . == "description"
  or . == "default"
  or . == "examples"
  or . == "deprecated"
  or . == "readOnly"
  or . == "writeOnly"
  or . == "$anchor"
  or . == "$dynamicAnchor"
  or . == "$vocabulary"
  or startswith("x-");

def without_annotations:
  with_entries(select(.key | annotation_key | not));

def pointer($ref):
  $ref | ltrimstr("#/") | split("/") | map(gsub("~1"; "/") | gsub("~0"; "~"));

# The target of a local `$ref`, or a canonical marker: a cycle already on the
# path, a missing target, or a reference into another document.
def resolve($root; $seen; $ref):
  if ($ref | startswith("#/") | not) then
    {"$external": $ref}
  elif ($seen | index($ref)) != null then
    {"$cycle": true}
  else
    ($root | getpath(pointer($ref))) as $target
    | if $target == null then {"$missing": $ref} else $target end
  end;

def type_set:
  if . == null then null elif type == "array" then . else [.] end;

# Both schemas apply beside a `$ref`. Merge the keywords they can share so a
# sibling removed, or moved into the target, compares equal to the same
# schema. A key that cannot be combined keeps a marker the diff reads as
# unequal unless both sides carry the same marker.
def merge_schema($a; $b):
  def merge_map($x; $y):
    ((($x | keys) + ($y | keys)) | unique) as $ks
    | [ $ks[] as $k
        | if ($x | has($k) | not) then {key: $k, value: $y[$k]}
          elif ($y | has($k) | not) then {key: $k, value: $x[$k]}
          else {key: $k, value: merge_schema($x[$k]; $y[$k])}
          end ] | from_entries;
  if ($a | type) != "object" or ($b | type) != "object" then
    {"allOf": [$a, $b]}
  else
    ((($a | keys) + ($b | keys)) | unique) as $ks
    | [ $ks[] as $k
        | if ($a | has($k) | not) then {key: $k, value: $b[$k]}
          elif ($b | has($k) | not) then {key: $k, value: $a[$k]}
          else
            ($a[$k]) as $x | ($b[$k]) as $y
            | if $x == $y then {key: $k, value: $x}
              elif $k == "required" then
                {key: $k, value: (($x + $y) | unique | sort_by(tojson))}
              elif $k == "type" then
                (($x | type_set) as $xs | ($y | type_set) as $ys
                 | ($xs - ($xs - $ys)) as $both
                 | if ($both | length) == 0 then {key: $k, value: {"$conflict": [$x, $y]}}
                   else {key: $k, value: $both} end)
              elif $k == "enum" then
                {key: $k, value: ($x - ($x - $y))}
              elif $k == "properties" or $k == "patternProperties"
                or $k == "dependentSchemas" then
                {key: $k, value: merge_map($x; $y)}
              elif $k == "minimum" or $k == "exclusiveMinimum"
                or $k == "minLength" or $k == "minItems" or $k == "minProperties" then
                if ($x | type) == "number" and ($y | type) == "number" then
                  {key: $k, value: ([$x, $y] | max)}
                else {key: $k, value: {"$conflict": [$x, $y]}} end
              elif $k == "maximum" or $k == "exclusiveMaximum"
                or $k == "maxLength" or $k == "maxItems" or $k == "maxProperties" then
                if ($x | type) == "number" and ($y | type) == "number" then
                  {key: $k, value: ([$x, $y] | min)}
                else {key: $k, value: {"$conflict": [$x, $y]}} end
              elif ($k == "items" or $k == "additionalProperties" or $k == "contains"
                or $k == "propertyNames" or $k == "unevaluatedProperties"
                or $k == "unevaluatedItems") and ($x | type) == "object"
                and ($y | type) == "object" then
                {key: $k, value: merge_schema($x; $y)}
              else
                {key: $k, value: {"$conflict": [$x, $y]}}
              end
          end ] | from_entries
  end;

def norm($root; $seen):
  def schema_keys:
    without_annotations
    | with_entries(
        if .key == "properties" or .key == "patternProperties"
          or .key == "dependentSchemas" then
          .value |= with_entries(.value |= norm($root; $seen))
        elif .key == "items" or .key == "additionalProperties"
          or .key == "not" or .key == "contains" or .key == "propertyNames"
          or .key == "if" or .key == "then" or .key == "else"
          or .key == "unevaluatedProperties" or .key == "unevaluatedItems"
          or .key == "contentSchema" then
          .value |= norm($root; $seen)
        elif .key == "prefixItems" or .key == "anyOf" or .key == "oneOf"
          or .key == "allOf" then
          .value |= map(norm($root; $seen))
        else .
        end
      )
    | if has("required") then .required |= sort_by(tojson) else . end
    | if has("type") and ((.type | type) == "array") then .type |= sort_by(tojson) else . end
    | if has("enum") then .enum |= sort_by(tojson) else . end
    | if has("anyOf") then .anyOf |= sort_by(tojson) else . end
    | if has("oneOf") then .oneOf |= sort_by(tojson) else . end
    | if has("allOf") then .allOf |= sort_by(tojson) else . end;
  if type == "object" and has("$ref") then
    . as $node
    | ."$ref" as $ref
    | ($node | without_annotations | del(."$ref")) as $siblings
    | resolve($root; $seen; $ref) as $target
    | if ($target | type) == "object"
        and ($target | has("$cycle") or has("$missing") or has("$external"))
      then
        if ($siblings | length) == 0 then $target
        else {"allOf": [$target, ($siblings | norm($root; $seen))]}
        end
      else
        ($target | norm($root; $seen + [$ref])) as $target_schema
        | if ($siblings | length) == 0 then $target_schema
          elif ($target_schema | type) == "object"
            and ($target_schema | has("$cycle") or has("$missing") or has("$external") | not)
            then merge_schema($target_schema; ($siblings | norm($root; $seen)))
          else {"allOf": [$target_schema, ($siblings | norm($root; $seen))]}
          end
      end
  elif type == "object" then
    schema_keys
  elif type == "array" then
    map(norm($root; $seen))
  else .
  end;

def handled_key:
  . == "type"
  or . == "properties"
  or . == "required"
  or . == "items"
  or . == "additionalProperties"
  or . == "enum"
  or . == "const"
  or . == "anyOf"
  or . == "oneOf"
  or . == "allOf"
  or . == "not"
  or . == "format"
  or . == "pattern"
  or . == "multipleOf"
  or . == "uniqueItems"
  or . == "minimum"
  or . == "exclusiveMinimum"
  or . == "minLength"
  or . == "minItems"
  or . == "minProperties"
  or . == "maximum"
  or . == "exclusiveMaximum"
  or . == "maxLength"
  or . == "maxItems"
  or . == "maxProperties";

def at($path): if ($path | length) == 0 then "" else " at \($path | join("."))" end;

def type_diff($b; $t; $path):
  (($b.type // null) | type_set) as $bt
  | (($t.type // null) | type_set) as $tt
  | if $bt == null and $tt == null then []
    elif $bt == null then [{path: ($path + ["type"]), what: "added type \($tt | tojson)\(at($path))"}]
    elif $tt == null then []
    elif ((($bt - $tt) - (if ($tt | index("number")) != null then ["integer"] else [] end)) | length) > 0 then
      [{path: ($path + ["type"]), what: "narrowed type from \($bt | tojson) to \($tt | tojson)\(at($path))"}]
    else [] end;

def bound_diff($b; $t; $path):
  [ ( "minimum", "exclusiveMinimum", "minLength", "minItems", "minProperties",
      "maximum", "exclusiveMaximum", "maxLength", "maxItems", "maxProperties"
    ) as $k
    | if ($t | has($k) | not) then empty
      elif ($b | has($k) | not) then
        {path: ($path + [$k]), what: "added \($k)\(at($path))"}
      elif $k == "minimum" or $k == "exclusiveMinimum" or $k == "minLength"
        or $k == "minItems" or $k == "minProperties" then
        if $t[$k] > $b[$k] then
          {path: ($path + [$k]), what: "raised \($k) from \($b[$k]) to \($t[$k])\(at($path))"}
        else empty end
      else
        if $t[$k] < $b[$k] then
          {path: ($path + [$k]), what: "lowered \($k) from \($b[$k]) to \($t[$k])\(at($path))"}
        else empty end
      end
  ];

def breaking($b; $t; $path):
  def comp($keyword):
    ($b[$keyword] // null) as $ba
    | ($t[$keyword] // null) as $ta
    | if $ba == null and $ta == null then []
      elif $ba == null then
        [{path: ($path + [$keyword]), what: "added a \($keyword) constraint\(at($path))"}]
      elif $ta == null then []
      elif ($ba | length) == ($ta | length) then
        [ range(0; $ba | length) as $i
          | breaking($ba[$i]; $ta[$i]; ($path + [$keyword, $i]))[] ]
      elif $keyword == "anyOf" then
        ([ $ba[] as $x | select(any($ta[]; . == $x) | not)
           | {path: ($path + [$keyword]), what: "removed an anyOf variant\(at($path))"} ])
      elif $keyword == "allOf" then
        ([ $ta[] as $x | select(any($ba[]; . == $x) | not)
           | {path: ($path + [$keyword]), what: "added an allOf variant\(at($path))"} ])
      else
        ([ $ba[] as $x | select(any($ta[]; . == $x) | not)
           | {path: ($path + [$keyword]), what: "removed a \($keyword) variant\(at($path))"} ]
         + [ $ta[] as $x | select(any($ba[]; . == $x) | not)
             | {path: ($path + [$keyword]), what: "added a \($keyword) variant\(at($path))"} ])
      end;
    def items_diff($b; $t; $path):
      (if ($b | has("items")) then $b.items else true end) as $bi
      | (if ($t | has("items")) then $t.items else true end) as $ti
      | if $bi == $ti then []
        elif $bi == true then
          if $ti == true then [] else [{path: ($path + ["items"]), what: "added an items constraint\(at($path))"}] end
        elif $ti == true then []
        elif $bi == false then []
        elif $ti == false then [{path: ($path + ["items"]), what: "disallowed all items\(at($path))"}]
        elif ($bi | type) == "object" and ($ti | type) == "object" then
          breaking($bi; $ti; ($path + ["items"]))
        else [{path: ($path + ["items"]), what: "changed the items schema\(at($path))"}] end;

    def additional_diff($b; $t; $path):
      (if ($b | has("additionalProperties")) then $b.additionalProperties else true end) as $ba
      | (if ($t | has("additionalProperties")) then $t.additionalProperties else true end) as $ta
      | if $ba == $ta then []
        elif $ba == false then []
        elif $ta == false then
          [{path: ($path + ["additionalProperties"]), what: "disallowed additional properties\(at($path))"}]
        elif $ta == true then []
        elif $ba == true then
          [{path: ($path + ["additionalProperties"]), what: "restricted additional properties\(at($path))"}]
        elif ($ba | type) == "object" and ($ta | type) == "object" then
          breaking($ba; $ta; ($path + ["additionalProperties"]))
        else
          [{path: ($path + ["additionalProperties"]), what: "changed the additional properties schema\(at($path))"}]
        end;

  if $b == $t then []
  elif (($b | type) == "object" and ($b | has("$cycle")))
    or (($t | type) == "object" and ($t | has("$cycle")))
    or (($b | type) == "object" and ($b | has("$missing")))
    or (($t | type) == "object" and ($t | has("$missing")))
    or (($b | type) == "object" and ($b | has("$external")))
    or (($t | type) == "object" and ($t | has("$external"))) then
    [{path: $path, what: "changed a recursive or unresolvable reference\(at($path))"}]
  elif ($b | type) == "object" and ($t | type) == "object" then
    type_diff($b; $t; $path)
    + (($b.properties // {}) as $bp | ($t.properties // {}) as $tp
       | [ $bp | keys[] as $k | select(($tp | has($k)) | not)
           | {path: ($path + ["properties", $k]), what: "lost property `\($k)`"} ]
         + [ $bp | keys[] as $k | select($tp | has($k))
             | breaking($bp[$k]; $tp[$k]; ($path + ["properties", $k]))[] ])
    + (($b.required // []) as $br | ($t.required // []) as $tr
       | [ $tr[] as $k | select(($br | index($k)) == null)
           | {path: ($path + ["required"]), what: "added required property `\($k)`"} ])
    + items_diff($b; $t; $path)
    + additional_diff($b; $t; $path)
    + (if ($b | has("enum")) and ($t | has("enum")) then
         [ (($b.enum - $t.enum)[]) as $v
           | {path: ($path + ["enum"]), what: "removed enum value \($v | tojson)"} ]
       elif ($t | has("enum")) then
         [{path: ($path + ["enum"]), what: "added an enum constraint\(at($path))"}]
       else [] end)
    + (if ($b | has("const")) and ($t | has("const")) then
         if $b.const == $t.const then [] else [{path: ($path + ["const"]), what: "changed const\(at($path))"}] end
       elif ($t | has("const")) then
         [{path: ($path + ["const"]), what: "added a const constraint\(at($path))"}]
       else [] end)
    + (if ($t | has("format")) and (($b | has("format")) | not) then
         [{path: ($path + ["format"]), what: "added format \($t.format | tojson)\(at($path))"}]
       elif ($t | has("format")) and $b.format != $t.format then
         [{path: ($path + ["format"]), what: "changed format from \($b.format | tojson) to \($t.format | tojson); a format change needs a version bump\(at($path))"}]
       else [] end)
    + (if ($t | has("pattern")) and (($b | has("pattern")) | not) then
         [{path: ($path + ["pattern"]), what: "added a pattern\(at($path))"}]
       elif ($t | has("pattern")) and $b.pattern != $t.pattern then
         [{path: ($path + ["pattern"]), what: "changed the pattern; a pattern change needs a version bump\(at($path))"}]
       else [] end)
    + bound_diff($b; $t; $path)
    + (if ($t | has("multipleOf")) and (($b | has("multipleOf")) | not) then
         [{path: ($path + ["multipleOf"]), what: "added multipleOf\(at($path))"}]
       elif ($b | has("multipleOf")) and ($t | has("multipleOf"))
         and $b.multipleOf != $t.multipleOf then
         if ($b.multipleOf | type) == "number" and ($t.multipleOf | type) == "number"
           and $t.multipleOf != 0 and ($b.multipleOf % $t.multipleOf) == 0 then []
         else [{path: ($path + ["multipleOf"]), what: "narrowed multipleOf from \($b.multipleOf) to \($t.multipleOf)\(at($path))"}]
         end
       else [] end)
    + (if $t.uniqueItems == true and $b.uniqueItems != true then
         [{path: ($path + ["uniqueItems"]), what: "required unique items\(at($path))"}]
       else [] end)
    + comp("anyOf")
    + comp("oneOf")
    + comp("allOf")
    + (if ($t | has("not")) and (($b | has("not")) | not) then
         [{path: ($path + ["not"]), what: "added a not constraint\(at($path))"}]
       elif ($t | has("not")) and $b.not != $t.not then
         [{path: ($path + ["not"]), what: "changed the not constraint\(at($path))"}]
       else [] end)
    + [ ((($b | keys) + ($t | keys)) | unique)[] as $k
        | select($k | handled_key | not)
        | if ($b | has($k)) and ($t | has($k)) then
            if $b[$k] == $t[$k] then empty
            else {path: ($path + [$k]), what: "changed \($k)\(at($path))"} end
          elif ($t | has($k)) then
            {path: ($path + [$k]), what: "added \($k) constraint\(at($path))"}
          else empty
          end ]
  else
    [{path: $path, what: "changed from \($b | tojson) to \($t | tojson)\(at($path))"}]
  end;

($base[0] | norm(. ; [])) as $bn
| ($tree[0] | norm(. ; [])) as $tn
| {breaking: breaking($bn; $tn; [])}
