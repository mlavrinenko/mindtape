"""Verify UX examples without running task text as shell commands."""

import difflib
import io
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib


DRIVER = Path(__file__).with_suffix('.typ').read_bytes()
MT = Path(shutil.which(os.environ.get('MT', 'mt')) or 'mt').resolve()


def require(ok, message):
    if not ok:
        sys.exit(message)


def git(*args):
    return subprocess.check_output(['git', *args])


def snapshot(tree, root, *paths):
    archive = git('archive', tree, '--', *paths)
    with tarfile.open(fileobj=io.BytesIO(archive)) as files:
        require(all(f.isdir() or f.isfile() for f in files), 'expected regular example files')
        files.extractall(root, filter='data')


def query(root, task, packages):
    # Match the project's local-package override, not a user's installed copy.
    package = packages / 'local/mindtape/0.4.0'
    package.mkdir(parents=True, exist_ok=True)
    (package / 'typst.toml').write_text(
        '[package]\nname = "mindtape"\nversion = "0.4.0"\nentrypoint = "prelude.typ"\n')
    shutil.copyfile(root / 'lib/prelude.typ', package / 'prelude.typ')
    fields = tomllib.loads((root / ".mindtape/config.toml").read_text())["tasks"]["fields"]
    result = subprocess.check_output([
        'typst', 'query', '--root', '.', '--package-path', str(packages),
        '--input', 'mindtape-declared=' + json.dumps(list(fields)),
        '--input', 'task=/' + str(task), '-', '<result>', '--field', 'value', '--one',
    ], cwd=root, input=DRIVER)
    return json.loads(result)


def approved(files):
    require(files, 'expected a labelled TO-BE example')
    result = {}
    for name, text in files:
        require(re.fullmatch(r'examples/[a-z0-9-]+/(?:[a-z0-9-]+\.console|\.mindtape/config\.toml|tasks/[a-z0-9-]+\.typ)', name),
                f'unsupported example path: {name}')
        require(name not in result, f'duplicate example: {name}')
        result[name] = text.encode()
    return result


def run(root, *args):
    return subprocess.check_output([MT, '-w', root, *args], timeout=30,
                                   env=dict(os.environ, MINDTAPE_DATA_HOME=''))


def verify(project):
    run(project, 'check', '-q')
    for transcript in sorted(project.glob('*.console')):
        command, _, expected = transcript.read_bytes().partition(b'\n')
        argv = shlex.split(command.decode())
        require(argv[:2] == ['$', 'mt'] and argv[2:3] in (['ls'], ['templates']),
                f'{transcript}: expected $ mt ls or $ mt templates')
        require(not any(a.startswith(('-w', '--worktree')) for a in argv[3:]),
                f'{transcript}: the example directory selects the project')
        actual = run(project, *argv[2:])
        if actual != expected:
            sys.exit(''.join(difflib.unified_diff(expected.decode().splitlines(True),
                                                  actual.decode().splitlines(True), str(transcript), 'mt')))


def staged(tmp):
    # Neither an unstaged correction nor a changed proposal can stand in for
    # the approved files. Compare the index with the previous commit's values.
    tree = git('write-tree').decode().strip()
    paths = git('diff', '--name-only', '--no-renames', '-z', 'HEAD', tree, '--', 'truth/tasks').decode().split('\0')[:-1]
    if not paths:
        return
    base, index = tmp / 'base', tmp / 'index'
    for rev, root in [('HEAD', base), (tree, index)]:
        snapshot(rev, root, 'lib', 'truth', 'examples', '.mindtape/config.toml')
    for task in paths:
        if not task.endswith('.typ') or not (index / task).is_file():
            continue
        kind, status, files = query(index, task, tmp / 'packages')
        if (kind, status) != ('ux-change', 'done'):
            continue
        require(len(paths) == 1, 'close one UX change at a time')
        kind, status, before = query(base, task, tmp / 'packages')
        require(kind == 'ux-change' and status in ('accepted', 'wip') and before == files,
                'return the changed example to draft for approval')
        changes = approved(before)
        changed = git('diff', '--name-only', '--no-renames', '-z', 'HEAD', tree, '--', 'examples').decode().split('\0')[:-1]
        require(set(changed) == changes.keys(), 'stage exactly the approved example paths')
        for name, data in changes.items():
            path = index / name
            require(path.is_file() and not path.stat().st_mode & 0o111 and path.read_bytes() == data,
                    f'{name}: staged file differs from approval')
        for project in {Path(name).parts[1] for name in changes}:
            verify(index / 'examples' / project)


def main(tmp, args):
    if args == ['--staged']:
        return staged(tmp)
    if not args:
        for project in sorted({p.parent for p in Path('examples').glob('*/*.console')}):
            verify(project)
        return
    task = Path(args[-1]).resolve()
    root = next(p for p in task.parents if (p / 'truth/prelude').is_dir())
    kind, _, files = query(root, task.relative_to(root), tmp / 'packages')
    require(kind == 'ux-change', 'expected a UX change')
    changes = approved(files)
    projects = {Path(name).parts[1] for name in changes}
    for project in projects:
        src = Path('examples') / project
        require((src / '.mindtape/config.toml').is_file(), f'unknown example: {src}')
        shutil.copytree(src, tmp / src, ignore=shutil.ignore_patterns('cache'))
    shutil.copytree('lib', tmp / 'lib')
    for name, data in changes.items():
        path = tmp / name
        if args[0] == '--close':
            require(path.is_file() and path.read_bytes() == data, f'{name}: apply the approved example first')
        else:
            require(not path.exists() or path.read_bytes() != data, f'{name}: example unchanged')
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
    if args[0] == '--review':
        return
    for project in projects:
        verify(tmp / 'examples' / project)
    if args[0] != '--close':
        emit_patch(tmp, changes)


def emit_patch(tmp, changes):
    # Compare only the approved paths, never caches created by verification.
    (tmp / 'a').mkdir()
    for name in changes:
        for side, source in [('a', Path(name)), ('b', tmp / name)]:
            if source.exists():
                dest = tmp / side / name
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source, dest)
    result = subprocess.run([
        'git', 'diff', '--no-index', '--no-prefix', '--no-color', '--no-ext-diff',
        '--no-renames', '--', 'a', 'b',
    ], cwd=tmp, stdout=subprocess.PIPE)
    require(result.returncode == 1, 'cannot compare the approved files')
    sys.stdout.buffer.write(result.stdout)


if __name__ == '__main__':
    try:
        with tempfile.TemporaryDirectory() as work:
            main(Path(work), sys.argv[1:])
    except (OSError, subprocess.SubprocessError, ValueError) as error:
        sys.exit(str(error))
