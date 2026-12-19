#!/usr/bin/env python3
"""Exercise the pack authorship guard against a throwaway Git index."""

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PACK = "crates/mindtape/src/packs/dates.toml"
EXAMPLE = "examples/own-kind/.mindtape/config.toml"
DATES = '[tasks.fields.x-due]\ntype = "date"\n'


def main(repo):
    env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
    env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull, NO_COLOR="1",
               MINDTAPE_CONFIG_HOME="", MINDTAPE_DATA_HOME="", MINDTAPE_CACHE_HOME="")
    if mt := shutil.which(env.get("MT", "mt")):
        env["MT"] = str(Path(mt).resolve())

    def run(*args):
        return subprocess.run(args, cwd=repo, env=env, text=True, capture_output=True, timeout=30)

    def git(*args):
        result = run("git", *args)
        assert result.returncode == 0, result.stderr
        return result.stdout

    def write(path, text):
        file = repo / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text, encoding="utf-8")

    def task(stem, kind, body, links="()"):
        status = "wip" if kind == "feat" else "accepted"
        write(f"truth/tasks/2026-12/{stem}.typ", f'''#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "{stem}",
  x-kind: "{kind}",
  status: {status}(2026, 12, 19),
  links: {links},
)

== TO-BE

{body}
''')

    def check(case, stem, *, passes=True):
        write(".git/COMMIT_EDITMSG", f"feat: add due dates\n\nRefs: {stem}\n")
        result = run(sys.executable, "contrib/practice.py", ".git/COMMIT_EDITMSG")
        assert (result.returncode == 0) == passes, f"{case}: {result.stdout}{result.stderr}"

    for rel in ("lib", "truth/prelude", "examples/own-kind"):
        shutil.copytree(ROOT / rel, repo / rel, ignore=shutil.ignore_patterns("cache"))
    for source in (ROOT / "truth").glob("*.typ"):
        shutil.copy2(source, repo / "truth" / source.name)
    (repo / "contrib").mkdir()
    for name in ("practice.py", "practice.typ", "golden.py", "golden.typ", "sessions.py"):
        shutil.copy2(ROOT / "contrib" / name, repo / "contrib" / name)
    write(".mindtape/config.toml", '''extends = ["mindtape:flow"]
[[typst.local-packages]]
name = "mindtape"
path = "lib"
[tasks]
roots = ["truth/tasks"]
[tasks.fields.x-kind]
type = "string"
[[tasks.links.kinds]]
name = "implements"
validate = "local-task-path"
''')
    example = (repo / EXAMPLE).read_text(encoding="utf-8").rstrip() + "\n\n" + DATES
    block = f'```toml\n{example.rstrip()}\n```\n#label("{EXAMPLE}")'
    declaration = f'#metadata("{EXAMPLE}") <mindtape:dates>'
    evidence = f"{declaration}\n\n{block}"
    task("dx", "dx-change", evidence)
    task("ux", "ux-change", evidence)
    task("undeclared", "dx-change", block)
    task("draft", "ux-change", evidence)
    draft = repo / "truth/tasks/2026-12/draft.typ"
    draft.write_text(draft.read_text().replace("accepted(", "proposed("))
    task("gap", "dx-change", '#metadata("work.typ") <mindtape:dates>',
         'edge("depends-on", "work.typ")[Needs conditional coloring]')
    task("mismatched", "dx-change", evidence.replace('metadata("examples/own-kind/', 'metadata("examples/other/'))
    task("implementation", "feat", "Add the due date pack.", 'edge("implements", "ux.typ")')
    write(PACK, "# Due dates.\n")
    git("init", "-q")
    git("config", "user.name", "Test")
    git("config", "user.email", "test@example.com")
    git("add", ".")
    git("commit", "-qm", "base")

    write(PACK, DATES)
    git("add", PACK)
    write(EXAMPLE, example)
    check("example only in working tree", "dx", passes=False)
    git("add", EXAMPLE)
    check("example staged with pack", "dx")
    git("restore", "--staged", PACK)
    git("commit", "-qm", "land the example")
    git("add", PACK)
    check("pack-only change with committed evidence", "dx")
    check("absent declaration", "undeclared", passes=False)
    check("unapproved example", "draft", passes=False)
    check("a gap cannot ship", "gap", passes=False)
    check("mismatched declaration", "mismatched", passes=False)
    check("evidence inherited from accepted UX", "implementation")
    write(PACK, DATES + 'noun = "deadline"\n')
    git("add", PACK)
    check("example lacks new policy", "dx", passes=False)
    write(PACK, DATES)
    git("add", PACK)

    git("commit", "-qm", "add the pack")
    write(PACK, "# Due dates.\n" + DATES)
    git("add", PACK)
    check("comment-only pack change", "undeclared")

    local = "examples/own-kind/dates.toml"
    write(local, DATES)
    write(EXAMPLE, example.removesuffix(DATES))
    task("local", "dx-change", f'''#metadata("{local}") <mindtape:dates>

```toml
{DATES.rstrip()}
```
#label("{local}")''')
    git("add", ".")
    git("commit", "-qm", "introduce a local pack")
    write(PACK, "# empty\n")
    git("add", PACK)
    git("commit", "-qm", "remove date settings")
    write(PACK, DATES)
    git("add", PACK)
    check("unloaded local pack", "local", passes=False)
    write(EXAMPLE, 'extends = ["./dates.toml"]\n' + example.removesuffix(DATES))
    git("add", EXAMPLE)
    check("loaded local pack", "local")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as work:
        main(Path(work))
