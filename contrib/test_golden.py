#!/usr/bin/env python3
"""Integration tests for contrib/golden.py in one throwaway repo."""

import json, os, shutil, subprocess, sys, tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GOLDEN = ROOT / "contrib" / "golden.py"
MT = Path(shutil.which(os.environ.get("MT", "mt")) or "mt").resolve()
TASK = "truth/tasks/2026-12/ux.typ"


def main():
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        repo = tmp / "repo"
        env = dict(os.environ, MT=str(MT), NO_COLOR="1", MINDTAPE_CONFIG_HOME="",
                   MINDTAPE_DATA_HOME="", MINDTAPE_CACHE_HOME="", GIT_CONFIG_NOSYSTEM="1",
                   GIT_CONFIG_GLOBAL=os.devnull)

        for key in list(env):
            if key.startswith("GIT_") and not key.startswith("GIT_CONFIG_"):
                del env[key]

        def run(*args, check=True, allow=False, cwd=repo):
            p = subprocess.run([str(a) for a in args], cwd=cwd, text=True, capture_output=True,
                               env=dict(env, MINDTAPE_DATA_HOME=str(tmp / "data") if allow else ""))
            if check and p.returncode:
                raise AssertionError(f"{' '.join(map(str, args))} failed:\n{p.stdout}{p.stderr}")
            return p

        def mt(*args, **kw): return run(MT, "-w", repo, *args, **kw)
        def golden(*args, check=True): return run(sys.executable, GOLDEN, *args, check=check)
        def refused(result, text): assert result.returncode and text in result.stdout + result.stderr, result.stdout + result.stderr

        repo.mkdir()
        for rel in ("lib", "truth/prelude", "examples/own-kind", ".mindtape/templates"):
            shutil.copytree(ROOT / rel, repo / rel, ignore=shutil.ignore_patterns("cache"))
        for source in (ROOT / "truth").glob("*.typ"): shutil.copy2(source, repo / "truth" / source.name)
        (repo / "contrib").mkdir()
        for name in ("golden.py", "golden.typ"): shutil.copy2(ROOT / "contrib" / name, repo / "contrib" / name)
        config_text = (ROOT / ".mindtape/config.toml").read_text()
        hooks = "".join("[[on.flip]]" + part for part in config_text.split("[[on.flip]]")[1:]
                        if "contrib/golden.py" in part)
        (repo / ".mindtape/config.toml").write_text(
            'extends = ["mindtape:flow"]\n'
            '[[typst.local-packages]]\nname = "mindtape"\npath = "lib"\n'
            '[tasks]\nroots = ["truth/tasks"]\n'
            '[tasks.fields.x-kind]\ntype = "string"\nrequired = "not terminal"\n'
            '[tasks.fields.x-assignee]\ntype = "string"\n' + hooks)
        for args in (("init", "-q"), ("config", "user.name", "Test"),
                     ("config", "user.email", "test@example.com"), ("add", "."), ("commit", "-qm", "base")):
            run("git", *args)

        example = repo / "examples/own-kind"
        old_cfg = (example / ".mindtape/config.toml").read_text()
        old_task = (example / "tasks/feature-export-the-report.typ").read_text()
        cfg = old_cfg + '\n[tasks.fields.x-owner]\ntype = "string"\nexamples = ["finance"]\n'
        task_text = old_task.replace('  x-kind: "feature",\n', '  x-kind: "feature",\n  x-owner: "finance",\n')
        (example / ".mindtape/config.toml").write_text(cfg)
        (example / "tasks/feature-export-the-report.typ").write_text(task_text)
        out = run(MT, "-w", example, "ls", "--columns", "title,x-owner", cwd=example).stdout
        run("git", "checkout", "--", "examples/own-kind")
        files = {"examples/own-kind/.mindtape/config.toml": cfg,
                 "examples/own-kind/tasks/feature-export-the-report.typ": task_text,
                 "examples/own-kind/report.console": "$ mt ls --columns title,x-owner\n" + out}
        files["examples/own-kind/finance.console"] = files["examples/own-kind/report.console"].replace(
            "ls --columns", "ls @features --columns").replace(
            "default view (not terminal and (start == none or start <= date(now())))",
            "features view (Feature work this project has not finished)")
        to_be = "\n\n".join(f"```text\n{text[:-1]}\n```\n#label(\"{name}\")" for name, text in files.items())
        values = tmp / "values.json"
        values.write_text(json.dumps({"title": "Check the own-kind example", "as-is": "The fixture lists only the title.",
                                      "to-be": to_be, "goals": "+ #Neutral(10)."}))
        mt("add", "-t", "ux-change", "-f", values, "--name", "ux", "--dir", "truth/tasks/2026-12", "--verify")
        task = repo / TASK; original = task.read_text()
        golden("--review", task)
        refused(golden("--close", task, check=False), "apply the approved example first")
        task.write_text(original.replace("report.console", "report.txt"))
        refused(golden("--review", task, check=False), "unsupported example path")
        task.write_text(original)
        mt("allow", allow=True)
        mt("flip", "accepted", "ux", allow=True)
        mt("flip", "wip", "ux", allow=True)
        refused(mt("done", "ux", allow=True, check=False), "apply the approved example first")
        run("git", "add", TASK)
        run("git", "commit", "-qm", "wip")
        patch = tmp / "approved.diff"
        patch.write_text(golden(task).stdout)
        run("git", "apply", "--check", patch)
        run("git", "apply", patch)
        for name, text in files.items():
            assert (repo / name).read_text() == text
        golden("--close", task)
        mt("done", "ux", allow=True)
        assert "status: done(" in task.read_text()
        run("git", "add", TASK, *files)
        golden("--staged")
        run("git", "reset", "-q", "HEAD", "--", "examples/own-kind/report.console")
        refused(golden("--staged", check=False), "stage exactly the approved example paths")
        run("git", "add", "examples/own-kind/report.console")
        golden("--staged")
        transcript = repo / "examples/own-kind/report.console"
        approved = transcript.read_text()
        transcript.write_text(approved.replace("Export the report", "Wrong report"))
        run("git", "add", "examples/own-kind/report.console")
        transcript.write_text(approved)
        refused(golden("--staged", check=False), "staged file differs from approval")
        run("git", "add", "examples/own-kind/report.console")
        golden("--staged")
        (repo / "examples/unrelated.txt").write_text("edited\n")
        run("git", "add", "examples/unrelated.txt")
        refused(golden("--staged", check=False), "stage exactly the approved example paths")


if __name__ == "__main__":
    main()
