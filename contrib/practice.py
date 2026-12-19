"""Check changed pack definitions against the project examples in the index."""

import shlex
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

sys.dont_write_bytecode = True
from golden import INPUTS, git, query, require, snapshot, verify

PACKS = 'crates/mindtape/src/packs'
DRIVER = Path(__file__).with_suffix('.typ').read_bytes()


def definitions(tree):
    paths = git('diff', '--name-only', '--diff-filter=AM', '--no-renames', '-z',
                'HEAD', tree, '--', PACKS).decode().split('\0')[:-1]
    for path in paths:
        if not path.endswith('.toml'):
            continue
        content = tomllib.loads(git('show', f'{tree}:{path}').decode())
        if git('ls-tree', 'HEAD', '--', path):
            if content == tomllib.loads(git('show', f'HEAD:{path}').decode()):
                continue
        yield 'mindtape:' + Path(path).stem, content


def refs(message):
    trailers = git('interpret-trailers', '--parse', message).decode()
    for line in trailers.splitlines():
        key, _, value = line.partition(':')
        if key.lower() == 'refs':
            names = shlex.shlex(value, posix=True)
            names.whitespace += ','
            names.whitespace_split = True
            names.commenters = ''
            yield from names


def contains(local, definition):
    # A project's config can also declare roots, statuses and other practices.
    if isinstance(definition, dict):
        return isinstance(local, dict) and all(
            k in local and contains(local[k], v) for k, v in definition.items())
    return type(local) is type(definition) and local == definition


def check(tmp, message):
    tree = git('write-tree').decode().strip()
    changed = dict(definitions(tree))
    if not changed:
        return
    root = tmp / 'index'
    snapshot(tree, root, *INPUTS)
    tasks = {p.stem: p for p in (root / 'truth/tasks').rglob('*.typ')}

    def read(task):
        return query(root, task.relative_to(root), tmp / 'packages', driver=DRIVER)

    examples = {}
    for stem in set(refs(message)) & tasks.keys():
        task = tasks[stem]
        direct, links, _ = read(task)
        examples.update(direct)
        for link in links:
            target = (task.parent / link).resolve()
            require(target in tasks.values(), f'{task.name}: unknown implementation target {link}')
            linked, _, approved = read(target)
            if approved:
                examples.update(linked)
    for pack, definition in changed.items():
        require(pack in examples, f'{pack}: declare a project example under TO-BE on a referenced task')
        name, source = examples[pack]
        file = root / name
        require(file.resolve().is_relative_to(root / 'examples') and file.is_file()
                and file.read_bytes() == source.encode(), f'{pack}: stage the labelled example {name}')
        project = root / 'examples' / Path(name).parts[1]
        config = tomllib.loads((project / '.mindtape/config.toml').read_text())
        uses = config.get('extends', [])
        require(pack not in uses, f'{pack}: the example project adopts the built-in')
        if file.parent == project:
            require('./' + file.name in uses, f'{pack}: load the local pack in the example project')
        if file.suffix == '.toml':
            require(contains(tomllib.loads(source), definition),
                    f'{pack}: the project example must include the pack definition')
        else:
            require(any(project.glob('cases/*/args.json')), f'{pack}: exercise the Typst example in a case')
        verify(project)


if __name__ == '__main__':
    try:
        with tempfile.TemporaryDirectory() as work:
            check(Path(work), sys.argv[1])
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
