"""Verify ``examples/<project>/cases/<name>/`` without a shell.

Required files: ``args.json`` (argv array, or array of argv arrays run in order)
and ``stdout.txt``. Optional: ``stdin.txt``, ``stderr.txt``, ``status.txt`` (one
status per command, default 0), and ``tty.txt`` (small input pre-fed to a PTY
for prompts; not with ``stdin.txt``). Each case gets a fresh copy with
``../../lib`` preserved and an isolated HOME/XDG environment; unknown commands,
selectors, unsafe options and escaping paths are refused.
"""

from collections import namedtuple
import difflib, json, os, re, select, shutil, subprocess, tempfile
from pathlib import Path

try:
    import pty
except ImportError:
    pty = None

LIMIT, MAX_COMMANDS, MAX_ARGS = 30, 16, 64
MAX_FILE, MAX_TTY = 1_000_000, 1024
CASE_FILES = "args.json stdout.txt stdin.txt stderr.txt status.txt tty.txt".split()
CASE_NAME = re.compile(r"[a-z0-9][a-z0-9-]*\Z")
COMMANDS = ("ls templates check add set flip rm mv link recur review fix find graph "
            "board dicts config").split()
UNSAFE_LONG = "--worktree --edit --interactive --force --commit-msg --commits --into --to".split()
Case = namedtuple("Case", "path commands stdin tty stdout stderr statuses")


class CaseFailure(SystemExit, AssertionError):
    pass


def _fail(message):
    raise CaseFailure(message)


def _read(path, limit=MAX_FILE):
    if path.is_symlink() or not path.is_file(): _fail(f"{path}: expected a regular file")
    if path.stat().st_size > limit: _fail(f"{path}: larger than {limit} bytes")
    return path.read_bytes()


def _unsafe_arg(arg):
    if arg.startswith("@") or "\0" in arg: return True
    for part in [arg, *arg.split("=")[1:], *arg.split("@")[1:]]:
        path = part.replace("\\", "/")
        if path.startswith("/") or re.match(r"^[A-Za-z]:", path) or ".." in path.split("/"):
            return True
    return False


def _check_argv(argv, label):
    if not argv or not argv[0]: _fail(f"{label}: empty command")
    if len(argv) > MAX_ARGS: _fail(f"{label}: more than {MAX_ARGS} arguments")
    command = argv[0]
    if command not in COMMANDS: _fail(f"{label}: unsafe or unsupported mt command: {command!r}")
    for arg in argv[1:]:
        if len(arg) > 4096 or _unsafe_arg(arg):
            _fail(f"{label}: unsafe argument: {arg!r}")
        if arg.startswith("--"):
            if arg.split("=", 1)[0] in UNSAFE_LONG:
                _fail(f"{label}: unsafe option: {arg.split('=', 1)[0]}")
        elif arg.startswith("-") and arg != "-":
            if command == "add" and arg.startswith(("-f", "-t")):
                suffix = arg[2:].lstrip("=")
                if any(ch in suffix for ch in "/\\") or ".." in suffix:
                    _fail(f"{label}: unsafe argument: {arg!r}")
            elif "w" in arg[1:] or "i" in arg[1:]:
                _fail(f"{label}: unsafe option: {arg}")


def _load_case(directory):
    for p in directory.iterdir():
        if p.name not in CASE_FILES or p.is_symlink(): _fail(f"{directory}: unsupported or unsafe file: {p.name}")
    args_path = directory / "args.json"
    try: raw = json.loads(_read(args_path))
    except (UnicodeDecodeError, json.JSONDecodeError) as err: _fail(f"{args_path}: {err}")
    if not isinstance(raw, list) or not raw: _fail(f"{args_path}: expected argv array or array of argv arrays")
    commands = [raw] if all(isinstance(x, str) for x in raw) else raw
    if len(commands) > MAX_COMMANDS or not all(
        isinstance(c, list) and all(isinstance(x, str) for x in c) for c in commands
    ):
        _fail(f"{args_path}: expected at most {MAX_COMMANDS} argv string arrays")
    for argv in commands: _check_argv(argv, directory)
    stdin_p, tty_p = directory / "stdin.txt", directory / "tty.txt"
    if stdin_p.exists() and tty_p.exists():
        _fail(f"{directory}: stdin.txt and tty.txt are mutually exclusive")
    stdin = _read(stdin_p) if stdin_p.exists() else b""
    tty = _read(tty_p, MAX_TTY) if tty_p.exists() else None
    stderr_p, status_p = directory / "stderr.txt", directory / "status.txt"
    stderr = _read(stderr_p) if stderr_p.exists() else b""
    statuses = [0] * len(commands)
    if status_p.exists():
        try: statuses = [int(x) for x in _read(status_p).split()]
        except ValueError as err: _fail(f"{status_p}: {err}")
        if len(statuses) != len(commands): _fail(f"{status_p}: expected {len(commands)} status line(s)")
    return Case(directory, commands, stdin, tty, _read(directory / "stdout.txt"), stderr, statuses)


def _load_cases(project):
    root = project / "cases"
    if not root.exists(): return []
    if root.is_symlink() or not root.is_dir(): _fail(f"{root}: expected a cases directory")
    cases = []
    for p in sorted(root.iterdir(), key=lambda p: p.name):
        if p.is_symlink() or not p.is_dir() or not CASE_NAME.fullmatch(p.name): _fail(f"{p}: unsupported case path")
        cases.append(_load_case(p))
    return cases


def _isolated_env(sandbox):
    home, temp = sandbox / "home", sandbox / "tmp"
    dirs = (home, temp, home / ".config", home / ".cache", home / ".local/share", home / ".local/state")
    for path in dirs: path.mkdir(parents=True, exist_ok=True)
    env = {
        "PATH": os.environ.get("PATH", os.defpath), "HOME": str(home),
        "USERPROFILE": str(home), "TMPDIR": str(temp), "TMP": str(temp), "TEMP": str(temp),
        "XDG_CONFIG_HOME": str(home / ".config"), "XDG_CACHE_HOME": str(home / ".cache"),
        "XDG_DATA_HOME": str(home / ".local/share"), "XDG_STATE_HOME": str(home / ".local/state"),
        "NO_COLOR": "1", "TERM": "dumb", "LC_ALL": "C.UTF-8", "LANG": "C.UTF-8",
        "MINDTAPE_CONFIG_HOME": "", "MINDTAPE_DATA_HOME": "", "MINDTAPE_CACHE_HOME": "",
        "EDITOR": "mt-no-such-editor", "VISUAL": "mt-no-such-editor",
        "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_TERMINAL_PROMPT": "0", "PAGER": "cat",
    }
    for key in ("SYSTEMROOT", "COMSPEC", "PATHEXT"):
        if key in os.environ: env[key] = os.environ[key]
    return env


def _fresh_copy(project, sandbox):
    dest = sandbox / "examples" / project.name
    dest.parent.mkdir(parents=True)
    shutil.copytree(project, dest, ignore=shutil.ignore_patterns(
        "cases", "cache", ".git", "__pycache__"))
    lib = project.parent.parent / "lib"
    if lib.is_dir(): shutil.copytree(lib, sandbox / "lib", ignore=shutil.ignore_patterns("cache"))
    return dest


def _spawn(mt, argv, cwd, env, **kwargs):
    try:
        done = subprocess.run(
            [str(mt), *argv], cwd=cwd, env=env, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, timeout=LIMIT, shell=False, check=False, **kwargs,
        )
    except subprocess.TimeoutExpired: _fail(f"mt {' '.join(argv)} timed out after {LIMIT}s")
    except OSError as err: _fail(f"can't run {mt}: {err}")
    return done.stdout, done.stderr, done.returncode


def _run(mt, argv, cwd, env, stdin, tty):
    if tty is None: return _spawn(mt, argv, cwd, env, input=stdin)
    if pty is None: _fail("tty.txt needs a POSIX pseudo-terminal")
    try: master, slave = pty.openpty()
    except OSError as err: _fail(f"can't open a PTY: {err}")
    try:
        os.set_blocking(master, False)
        view = memoryview(tty)
        while view:
            try: view = view[os.write(master, view):]
            except BlockingIOError:
                if not select.select([], [master], [], LIMIT)[1]: _fail("tty input timed out")
        return _spawn(mt, argv, cwd, env, stdin=slave)
    finally:
        os.close(master); os.close(slave)


def _compare(case, stdout, stderr, statuses):
    problems = []
    for expected, actual, name in ((case.stdout, stdout, "stdout"), (case.stderr, stderr, "stderr")):
        if expected != actual:
            diff = difflib.unified_diff(
                expected.decode("utf-8", "backslashreplace").splitlines(True),
                actual.decode("utf-8", "backslashreplace").splitlines(True),
                f"{name} expected", "actual")
            problems.append("".join(diff) or f"{name}: expected {expected!r}, got {actual!r}\n")
    if statuses != case.statuses:
        problems.append(f"status: expected {case.statuses}, got {statuses}\n")
    if problems: _fail(f"{case.path}: verification failed\n{''.join(problems)}")


def verify(project: Path, mt: Path) -> None:
    """Run every case under ``project/cases`` on its own fresh project copy."""
    project, mt = Path(project).resolve(), Path(mt).resolve()
    if not project.is_dir(): _fail(f"{project}: not a project directory")
    if not mt.is_file() or not os.access(mt, os.X_OK): _fail(f"{mt}: not an executable file")
    for case in _load_cases(project):
        with tempfile.TemporaryDirectory(prefix="mindtape-sessions-") as work:
            sandbox = Path(work)
            cwd, env = _fresh_copy(project, sandbox), _isolated_env(sandbox)
            out, err, statuses = bytearray(), bytearray(), []
            for argv in case.commands:
                o, e, status = _run(mt, argv, cwd, env, case.stdin, case.tty)
                out.extend(o); err.extend(e); statuses.append(status)
            _compare(case, bytes(out), bytes(err), statuses)
