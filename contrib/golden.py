"""Verify UX examples without running task text as shell commands."""

import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib

sys.dont_write_bytecode = True
import sessions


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


def query(root, task, packages, *, drafts=True, driver=DRIVER):
    # Match the project's local-package override, not a user's installed copy.
    package = packages / 'local/mindtape/0.4.0'
    package.mkdir(parents=True, exist_ok=True)
    (package / 'typst.toml').write_text(
        '[package]\nname = "mindtape"\nversion = "0.4.0"\nentrypoint = "prelude.typ"\n')
    shutil.copyfile(root / 'lib/prelude.typ', package / 'prelude.typ')
    fields = tomllib.loads((root / ".mindtape/config.toml").read_text())["tasks"]["fields"]
    result = subprocess.check_output([
        'typst', 'eval', '--root', '.', '--package-path', str(packages),
        '--input', 'mindtape-declared=' + json.dumps(list(fields)),
        '--input', 'drafts=' + str(int(drafts)),
        '--input', 'task=/' + str(task), '--in', '-',
        '{ let hits = query(<result>); assert(hits.len() == 1); hits.first().value }',
    ], cwd=root, input=driver)
    return json.loads(result)


def approved(files):
    require(files, 'expected a labelled TO-BE example')
    result = {}
    for name, text in files:
        case = r'cases/[a-z0-9-]+/(?:args\.json|(?:std(?:in|out|err)|status|tty)\.txt)'
        allowed = rf'examples/[a-z0-9-]+/(?:{case}|[a-z0-9-]+\.toml|\.mindtape/config\.toml|tasks/[a-z0-9-]+\.typ)'
        require(re.fullmatch(allowed, name), f'unsupported example path: {name}')
        require(name not in result, f'duplicate example: {name}')
        result[name] = None if text is None else text.encode()
    return result


def verify(project):
    require((project / '.mindtape/config.toml').is_file(), f'missing config: {project}')
    subprocess.run([MT, '-w', project, 'check', '-q'], timeout=30, check=True,
                   env=dict(os.environ, MINDTAPE_DATA_HOME=''))
    sessions.verify(project, MT)


def check_result(path, data, name, *, staged=False):
    if data is None:
        require(not path.exists(), f'{name}: delete the approved file first')
    else:
        require(path.is_file() and not path.stat().st_mode & 0o111 and path.read_bytes() == data,
                f'{name}: staged file differs from approval' if staged
                else f'{name}: apply the approved example first')


ACTIVE = ('accepted', 'wip')
INPUTS = ('lib', 'truth', 'examples', '.mindtape/config.toml')


def receipt(task):
    # Only needed between the flip and its commit. Bind it to this draft so
    # returning to proposed and committing it requires another review.
    key = hashlib.sha256(os.fsencode(task)).hexdigest()
    return Path(git('rev-parse', '--git-path', 'mt-review-' + key).decode().strip())


def fingerprint(root, files):
    # Hash the proposal too: a staged correction must not silently change what
    # the owner approved. Missing, empty and deleted files are distinct.
    entries = []
    for name, result in files:
        path = root / name
        require(not path.is_symlink() and path.resolve().is_relative_to(root.resolve()),
                f'{name}: expected a regular example file')
        if path.exists():
            require(path.is_file() and not path.stat().st_mode & 0o111,
                    f'{name}: expected a regular example file')
        digest = hashlib.sha256(path.read_bytes()).hexdigest() if path.exists() else None
        entries.append((name, digest, result))
    return hashlib.sha256(json.dumps(entries).encode()).hexdigest()


def review_stamp(task, root, files):
    draft = git('log', '-1', '--format=%H', '--', task).decode().strip()
    return draft + ':' + fingerprint(root, files)


def check_baseline(tmp, task, files, current):
    # A WIP stamp or an assignee edit is not a new approval. Walk only commits
    # that touched the task, stopping at its last draft.
    expected = None
    shallow = Path(git('rev-parse', '--git-path', 'shallow').decode().strip())
    boundaries = set(shallow.read_text().splitlines()) if shallow.exists() else set()
    for rev in git('log', '--first-parent', '--format=%H', '--', task).decode().splitlines():
        root = tmp / rev
        if not root.exists():
            snapshot(rev, root, *INPUTS)
        if not (root / task).is_file():
            break
        kind, status, past = query(root, task, tmp / 'packages', drafts=False)
        if kind != 'ux-change' or status not in ACTIVE:
            break
        require(rev not in boundaries, f'{task}: fetch the full approval history before promotion')
        require(past == files, f'{task}: return the changed example to draft for approval')
        expected = fingerprint(root, past)
    require(expected, f'{task}: commit the approval first')
    require(expected == fingerprint(current, files),
            f'{task}: stale example baseline; return to draft and review again')


def staged(tmp):
    # Neither an unstaged correction nor a changed proposal can stand in for
    # the approved files. Compare the index with the previous commit's values.
    tree = git('write-tree').decode().strip()
    paths = git('diff', '--name-only', '--no-renames', '-z', 'HEAD', tree, '--', 'truth/tasks').decode().split('\0')[:-1]
    if not paths:
        return
    base, index = tmp / 'base', tmp / 'index'
    snapshot(tree, index, *INPUTS)
    changes = {}
    for task in paths:
        if not task.endswith('.typ') or not (index / task).is_file():
            continue
        kind, status, files = query(index, task, tmp / 'packages', drafts=False)
        if kind != 'ux-change' or status not in (*ACTIVE, 'done'):
            continue
        outcomes = approved(files)
        if not base.exists():
            snapshot('HEAD', base, *INPUTS)
        prior = query(base, task, tmp / 'packages', drafts=False) if (base / task).is_file() else None
        if not prior or prior[0] != 'ux-change' or prior[1] not in ACTIVE:
            require(status != 'done', 'commit the approved task before closing it')
            stamp = receipt(task)
            require(stamp.is_file() and stamp.read_text() == review_stamp(task, index, files),
                    f'{task}: stage the reviewed examples and proposal or repeat mt accepted')
            continue
        require(prior[2] == files, 'return the changed example to draft for approval')
        if status != 'done':
            continue
        check_baseline(tmp, task, files, base)
        for name, data in outcomes.items():
            require(name not in changes or changes[name] == data, f'conflicting approvals: {name}')
            changes[name] = data
    if not changes:
        return
    changed = git('diff', '--name-only', '--no-renames', '-z', 'HEAD', tree, '--', 'examples').decode().split('\0')[:-1]
    require(changes.keys() <= set(changed), 'stage all approved example paths')
    for name, data in changes.items():
        check_result(index / name, data, name, staged=True)
    for project in {Path(name).parts[1] for name in changed}:
        root = index / 'examples' / project
        if project in {Path(name).parts[1] for name in changes} or (root / 'cases').is_dir():
            verify(root)


def main(tmp, args):
    if args == ['--staged']:
        return staged(tmp)
    if not args:
        for project in sorted({p.parent for p in Path('examples').glob('*/cases')}):
            verify(project)
        return
    task = Path(args[-1]).resolve()
    root = next(p for p in task.parents if (p / 'truth/prelude').is_dir())
    task = task.relative_to(root)
    kind, status, files = query(root, task, tmp / 'packages')
    require(kind == 'ux-change', 'expected a UX change')
    changes = approved(files)
    if args[0] == '--close':
        snapshot('HEAD', tmp / 'base', 'examples')
        check_baseline(tmp, task, files, tmp / 'base')
    elif args[0] != '--review' and status in ACTIVE:
        check_baseline(tmp, task, files, Path.cwd())
    projects = {Path(name).parts[1] for name in changes}
    for project in projects:
        src = Path('examples') / project
        require((src / '.mindtape/config.toml').is_file(), f'unknown example: {src}')
        shutil.copytree(src, tmp / src, ignore=shutil.ignore_patterns('cache'))
    shutil.copytree('lib', tmp / 'lib')
    if args[0] == '--review':
        stamp = review_stamp(task, Path.cwd(), files)
    for name, data in changes.items():
        path = tmp / name
        if args[0] == '--close':
            check_result(path, data, name)
        elif data is None:
            require(path.is_file(), f'{name}: cannot delete a missing file')
            path.unlink()
            if path.parent.parent.name == 'cases' and not any(path.parent.iterdir()):
                path.parent.rmdir()
        else:
            require(not path.exists() or path.read_bytes() != data, f'{name}: example unchanged')
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
    if args[0] == '--review':
        receipt(task).write_text(stamp)
        return
    for project in projects:
        verify(tmp / 'examples' / project)
    if args[0] != '--close':
        emit_patch(tmp, changes)


def emit_patch(tmp, changes):
    # Compare only the approved paths, never caches created by verification.
    (tmp / 'a').mkdir()
    (tmp / 'b').mkdir()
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
