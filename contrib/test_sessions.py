#!/usr/bin/env python3
"""Tests for contrib/sessions.py against real mt and a probe."""

import json, os, shutil, sys, tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sessions

ROOT = Path(__file__).resolve().parent.parent
MT = Path(shutil.which(os.environ.get("MT", "mt")) or "mt").resolve()
TASK = "feature-export-the-report"
REPORT = ("TITLE\nExport the report\n\n1 of 1 task · default view "
          "(not terminal and (start == none or start <= date(now())))\n")


def workspace(tmp):
    base = tmp / "workspace"
    base.mkdir()
    shutil.copytree(ROOT / "examples/own-kind", base / "examples/own-kind",
                    ignore=shutil.ignore_patterns("cache", "cases"))
    shutil.copytree(ROOT / "lib", base / "lib")
    return base / "examples/own-kind"


def add_case(project, name, args, stdout="", **files):
    directory = project / "cases" / name
    directory.mkdir(parents=True)
    (directory / "args.json").write_text(json.dumps(args) + "\n")
    (directory / "stdout.txt").write_text(stdout)
    for key, value in files.items():
        (directory / f"{key}.txt").write_bytes(
            value.encode() if isinstance(value, str) else value)


def refuses(call, needle):
    try: call()
    except (SystemExit, AssertionError) as err:
        assert needle in str(err), f"{needle!r} not in {str(err)!r}"
    else: raise AssertionError(f"expected refusal containing {needle!r}")


def test_report_fixture():
    sessions.verify(ROOT / "examples/own-kind", MT)


def test_normal_write_fresh_copy_and_multi_command():
    with tempfile.TemporaryDirectory() as work:
        project = workspace(Path(work))
        task = project / "tasks" / f"{TASK}.typ"
        original = task.read_bytes()
        add_case(project, "normal", ["ls", "--columns", "title"], REPORT)
        changed = REPORT.replace("Export the report", "Export the CSV report")
        add_case(project, "a-write", [
            ["set", TASK, "title=Export the CSV report"],
            ["ls", "--columns", "title"],
        ], f'set {TASK} (Export the report): title: "Export the CSV report"\n'
           f"next: mt eval {TASK}\n" + changed)
        add_case(project, "b-fresh", ["ls", "--columns", "title"], REPORT)
        sessions.verify(project, MT)
        assert task.read_bytes() == original


def test_refusal_and_real_prompt():
    with tempfile.TemporaryDirectory() as work:
        project = workspace(Path(work))
        add_case(project, "refusal", ["rm", TASK],
                 stderr="error: can't ask for confirmation without a terminal\n"
                        "hint: pass --yes to remove without asking\n",
                 status="1\n")
        add_case(project, "prompt", ["rm", TASK],
                 "deleted 1 task:\n  - tasks/feature-export-the-report.typ\n",
                 stderr="rm will delete 1 task:\n"
                        "  - tasks/feature-export-the-report.typ\nContinue? [y/N] ",
                 status="0\n", tty=b"y\n")
        sessions.verify(project, MT)


def test_isolation_and_relative_lib():
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        project = workspace(tmp)
        probe = tmp / "probe-mt"
        probe.write_text(
            f"#!{sys.executable}\n"
            "import os\n"
            "from pathlib import Path\n"
            "cwd, home = Path.cwd(), Path(os.environ['HOME'])\n"
            "assert cwd.parts[-2:] == ('examples', 'own-kind')\n"
            "assert cwd.parent.parent == home.parent\n"
            "assert (cwd.parent.parent / 'lib/prelude.typ').is_file()\n"
            "assert home.is_dir() and os.environ['XDG_CONFIG_HOME'] == str(home / '.config')\n"
            "assert os.environ.get('MINDTAPE_WORKTREE') is None\n"
            "assert os.environ.get('MINDTAPE_DATA_HOME') == ''\n"
            "assert os.environ.get('EDITOR') == 'mt-no-such-editor'\n"
            "print('isolated')\n"
        )
        probe.chmod(0o755)
        add_case(project, "probe", ["ls"], "isolated\n")
        sessions.verify(project, probe)


def test_rejects_unsafe_and_invalid_cases():
    unsafe = [
        (["-w", "/tmp", "ls"], "unsafe or unsupported"),
        (["ls", "--worktree", "/tmp"], "unsafe option"),
        (["ls", "--interactive"], "unsafe option"),
        (["ls", "-i"], "unsafe option"),
        (["ls", "-vw", "/tmp"], "unsafe option"),
        (["ls", "-vwi", "/tmp"], "unsafe option"),
        (["go", TASK], "unsafe or unsupported"),
        (["add", "--name", "../escape", "Thing"], "unsafe argument"),
        (["add", "--dir", "/tmp", "Thing"], "unsafe argument"),
        (["add", "--dir=/tmp", "Thing"], "unsafe argument"),
        (["add", "--values", "../x", "Thing"], "unsafe argument"),
        (["add", "-f../x", "Thing"], "unsafe argument"),
        (["add", "--dir", "-w", "Thing"], "unsafe option"),
        (["add", "-f", "-w", "Thing"], "unsafe option"),
        (["check", "--commit-msg", "msg"], "unsafe option"),
    ]
    for argv, needle in unsafe:
        with tempfile.TemporaryDirectory() as work:
            project = workspace(Path(work))
            add_case(project, "unsafe", argv)
            refuses(lambda: sessions.verify(project, MT), needle)
    with tempfile.TemporaryDirectory() as work:
        project = workspace(Path(work))
        add_case(project, "both", ["ls"], REPORT, stdin=b"", tty=b"")
        refuses(lambda: sessions.verify(project, MT), "mutually exclusive")
    with tempfile.TemporaryDirectory() as work:
        project = workspace(Path(work))
        add_case(project, "wrong", ["ls"], "wrong\n")
        refuses(lambda: sessions.verify(project, MT), "verification failed")


def main():
    assert MT.is_file(), f"mt not found at {MT}"
    for test in (
        test_report_fixture, test_normal_write_fresh_copy_and_multi_command,
        test_refusal_and_real_prompt, test_isolation_and_relative_lib,
        test_rejects_unsafe_and_invalid_cases,
    ):
        test()
        print(f"ok: {test.__name__}")


if __name__ == "__main__":
    main()
