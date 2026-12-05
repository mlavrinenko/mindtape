#!/usr/bin/env bash
# .just/scripts/_doc-blocks-control.sh: the control `just docs::blocks`
# runs before it scans the real tree. Runs from the repo root and writes only
# to a temp dir, since `just check` runs its arms in parallel.
#
# A scan that finds nothing looks the same as a scanner that doesn't read,
# such as after a typstyle bump changes the `--ast` format. So the control
# scans synthetic files carrying every known-bad shape and every known-good
# one, and requires the exact rows below.
set -eo pipefail

# shellcheck source=.just/scripts/_doc-blocks-lib.sh
source .just/scripts/_doc-blocks-lib.sh

fail_control() {
    echo "check-doc-blocks: control failed: $*" >&2
    exit 1
}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Each line from 2 down is one bad shape, so its line number is its name.
cat >"$tmp/bad.typ" <<'EOF'
= Bad
```sh
mt ls
```
````typ
```nested```
````
#let d = (examples: ```sh
mt add
```,)
#raw("a\nb", lang: "sh", block: true)
#raw("a" + "b", block: true)
// docs:hand-typed a reason no longer excuses a block
#raw("c\nd", block: true)
#raw(("a", "b").join("\n"), block: true)
#raw("a\n".trim(), block: x)
#let lines = ("a", "b")
#raw(lines.join("\n"), block: true)
#let f(x) = raw(x, block: true)
#f("lit")
#let g(pre, body: "") = { let t = body.trim(); raw(strip(t), block: true) }
#g(1, body: "lit")
#let h(y) = f(y)
#h("lit")
#let code = raw.with(lang: "sh", block: true)
#code("lit")
#f(lines)
#terminal("defined in good.typ")
#let k = (x) => f(x)
#k("lit")
#raw(```sh
mt ls
```.text, block: true)
EOF

cat >"$tmp/good.typ" <<'EOF'
= Good
#raw(read("x.json"), lang: "json", block: true)
#raw(render-slices(slices, (("id", "note"),), comment: "#"), lang: "toml", block: true)
#raw(fact.code, block: true)
#raw(dsl.join("\n"), lang: "typ", block: true)
#raw("inline") and #raw("x", block: false)
inline ```sh mt ls``` and `code`
// ```sh
// mt ls
// ```
/// ```typst
/// #x
/// ```
#let terminal(body) = raw(body.trim("\n"), block: true)
#terminal(read("out.txt"))
#let pick(fact, name) = { let f = fact.items.find(i => i.name == name); raw(f.code, block: true) }
#pick(fw, "ice")
#let pick2(fact, name) = raw(fact.at(name), block: true)
#pick2(fw, "ice")
#let slug = "ls"
#terminal(read("../generated/" + slug + ".txt"))
#let capture(name) = terminal(read("../generated/" + name + ".txt"))
#capture("ls")
#let pick3(fact, name) = raw(first-of(fact, i => i.name == name), block: true)
#pick3(fw, "ice")
#let fmt = (x) => "- " + x
#raw(fmt(item), block: true)
#let s = "a ``` b"
EOF

(cd "$tmp" && doc_blocks_scan bad.typ good.typ) | cut -f1-3 >"$tmp/got" ||
    fail_control "the scan itself failed"
{
    for l in 2 5 8 11 12 14 15 16 18 20 22 24 26 27 28 30 31; do printf 'bad.typ\t%s\tblock\n' "$l"; done
} >"$tmp/want"
diff "$tmp/want" "$tmp/got" >"$tmp/diff" ||
    fail_control "scan rows differ from the fixture's (- want, + got): $(cat "$tmp/diff")"

# The judge fails every row, by file and line, and passes an empty scan.
printf 'a.typ\t3\tblock\ta fenced block\n' >"$tmp/scan"
rc=0
doc_blocks_judge "$tmp/scan" 2>"$tmp/judge" || rc=$?
if [ "$rc" -eq 0 ] || ! grep -qF 'a.typ:3: a fenced block is typed by hand' "$tmp/judge"; then
    fail_control "the judge passed or misnamed a block: $(cat "$tmp/judge")"
fi
: >"$tmp/scan"
doc_blocks_judge "$tmp/scan" 2>"$tmp/judge" ||
    fail_control "the judge refused an empty scan: $(cat "$tmp/judge")"
