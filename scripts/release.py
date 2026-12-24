#!/usr/bin/env python3
"""Publishes a version of BananaDeck and BlueBerry, one step after the other.

    python3 scripts/release.py 0.2.0          # checks everything and says what it would do
    python3 scripts/release.py 0.2.0 --go     # does it

The two repositories carry the same version, and their releases depend on each other in one
direction only: the BananaDeck add-on is BlueBerry, taken at the same tag, with `addon/` of this
repository added (scripts/build_addon.py). So
the order is fixed, and each step waits for the one before:

  1. checks: both clones (this one and ../BlueBerry) on main, clean, level with GitHub; the
     version is higher than the current one; each CHANGELOG.md has its `## <version>` section;
  2. writes the version in the files that hold it (and builds the bundled Elgato profiles again,
     which name it: this needs `cargo`), commits and pushes, in both repositories;
  3. BlueBerry: publishes the release as a pre-release, with the section of the changelog as
     its notes, and waits for its CI, which attaches the files and makes it the latest one;
  4. BananaDeck: the same;
  5. checks that both releases are the latest ones and that every download link answers.

It stops at the first step that fails, and can be run again with the same version: a step
already done is skipped. Nothing is ever forced or deleted. It needs `git` and `gh`, signed in
with an account that can push to main. The websites need nothing: they link to the latest
releases.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
OWNER = 'JaiPasDBlaZz'
WAIT = 90 * 60  # seconds, for one CI


@dataclass(frozen=True)
class Repo:
    name: str
    folder: Path
    files: tuple[tuple[str, str], ...]  # (file, pattern with the version as its group 2)
    assets: tuple[str, ...]  # what its CI attaches; {} is the version
    links: tuple[str, ...]  # files the websites and the guides link to
    after: tuple[tuple[str, ...], ...] = ()  # commands that write again what holds the version

    @property
    def slug(self) -> str:
        return f'{OWNER}/{self.name}'


# The first file of each is the one that says the current version.
BLUEBERRY = Repo(
    'BlueBerry', HERE.parent / 'BlueBerry',
    (('blueberry/blender_manifest.toml', r'(?m)^(version = ")([^"]+)(")'),
     ('pyproject.toml', r'(?m)^(version = ")([^"]+)(")'),
     ('uv.lock', r'(?m)^(name = "blueberry"\nversion = ")([^"]+)(")')),
    ('BlueBerry-{}.zip', 'BlueBerry.zip'),
    ('BlueBerry.zip',),
)
BANANADECK = Repo(
    'BananaDeck', HERE,
    (('Cargo.toml', r'(?m)^(version = ")([^"]+)(")'),
     ('Cargo.lock', r'(?m)^(name = "banana-deck"\nversion = ")([^"]+)(")'),
     ('plugin/jaipasdblazz.banana-deck.sdPlugin/manifest.json', r'("Version": ")([^"]+?)(\.0")'),
     ('addon/blender_manifest.toml', r'(?m)^(version = ")([^"]+)(")')),
    ('BananaDeck-addon-{}.zip', 'BananaDeck-addon.zip', 'index.json',
     'jaipasdblazz.banana-deck.streamDeckPlugin'),
    ('BananaDeck-addon.zip', 'index.json', 'jaipasdblazz.banana-deck.streamDeckPlugin'),
    # The bundled Elgato profiles name the version of the plugin: tests/elgato_profiles.rs.
    (('cargo', 'run', '--quiet', '--locked', '--example', 'build_elgato_profiles'),),
)
ORDER = (BLUEBERRY, BANANADECK)  # BananaDeck needs the tag of BlueBerry


class Stop(Exception):
    """A step failed: the message says what to do."""


def run(*cmd: str, cwd: Path | None = None, check: bool = True) -> str:
    done = subprocess.run(cmd, cwd=cwd, text=True, capture_output=True, check=False)
    if check and done.returncode:
        raise Stop(f'`{" ".join(cmd)}` failed:\n{(done.stderr or done.stdout).strip()}')
    return done.stdout.strip()


def key(version: str) -> tuple[int, ...]:
    return tuple(int(part) for part in version.split('.'))


def current(repo: Repo) -> str:
    file, pattern = repo.files[0]
    return re.search(pattern, (repo.folder / file).read_text(encoding='utf-8'))[2]


def notes(repo: Repo, version: str) -> str:
    """The section of the version in CHANGELOG.md, without its heading."""
    text = (repo.folder / 'CHANGELOG.md').read_text(encoding='utf-8')
    found = re.search(rf'(?ms)^## {re.escape(version)}\b[^\n]*\n(.*?)(?=^## |\Z)', text)
    if not found or not found[1].strip():
        raise Stop(f'{repo.name}: CHANGELOG.md has no `## {version}` section. Write it, commit, run again.')
    return found[1].strip() + '\n'


def write_version(repo: Repo, version: str, go: bool) -> bool:
    """True if a file had to change."""
    changed = []
    for file, pattern in repo.files:
        path = repo.folder / file
        text = path.read_text(encoding='utf-8')
        new, count = re.subn(pattern, lambda m: m[1] + version + m[3], text)
        if count != 1:
            raise Stop(f'{repo.name}: {count} version lines in {file}, expected 1')
        if new != text:
            changed.append(file)
            if go:
                path.write_text(new, encoding='utf-8')
    if changed:
        print(f'  {repo.name}: version {version} in {", ".join(changed)}')
        for command in repo.after:
            print(f'  {repo.name}: {" ".join(command)}')
            if go:
                run(*command, cwd=repo.folder)
    return bool(changed)


def check_clone(repo: Repo) -> None:
    if not (repo.folder / '.git').exists():
        raise Stop(f'{repo.name}: no clone at {repo.folder}')
    if run('git', 'branch', '--show-current', cwd=repo.folder) != 'main':
        raise Stop(f'{repo.name}: not on main')
    if run('git', 'status', '--porcelain', cwd=repo.folder):
        raise Stop(f'{repo.name}: files are changed or untracked. Commit or put them aside first.')
    run('git', 'fetch', '--quiet', 'origin', 'main', cwd=repo.folder)
    behind, ahead = run('git', 'rev-list', '--left-right', '--count', 'origin/main...HEAD', cwd=repo.folder).split()
    if behind != '0':
        raise Stop(f'{repo.name}: main is {behind} commit(s) behind GitHub. Pull first.')
    if ahead != '0':
        print(f'  {repo.name}: {ahead} local commit(s) will be pushed with the version')


def release(repo: Repo, tag: str) -> dict | None:
    out = run('gh', 'release', 'view', tag, '-R', repo.slug, '--json', 'isPrerelease,isDraft,assets', check=False)
    return json.loads(out) if out else None


def latest(repo: Repo) -> str:
    return run('gh', 'release', 'view', '-R', repo.slug, '--json', 'tagName', '-q', '.tagName', check=False)


def complete(repo: Repo, tag: str, version: str) -> bool:
    found = release(repo, tag)
    if not found or found['isPrerelease'] or found['isDraft'] or latest(repo) != tag:
        return False
    names = {asset['name'] for asset in found['assets']}
    return all(name.format(version) in names for name in repo.assets)


def wait_for_ci(repo: Repo, tag: str) -> None:
    """The run that the publication of the release started, followed to its end."""
    print(f'  {repo.name}: waiting for the CI of {tag}')
    limit, run_id = time.time() + WAIT, None
    while time.time() < limit:
        runs = json.loads(run('gh', 'run', 'list', '-R', repo.slug, '--workflow', 'ci.yml', '--event', 'release',
                              '--branch', tag, '--limit', '1', '--json', 'databaseId,status,conclusion,url'))
        if runs:
            if run_id is None:
                run_id = runs[0]['databaseId']
                print(f'  {repo.name}: {runs[0]["url"]}')
            if runs[0]['status'] == 'completed':
                if runs[0]['conclusion'] != 'success':
                    raise Stop(f'{repo.name}: the CI ended with "{runs[0]["conclusion"]}". The release stays a '
                               f'pre-release and the previous one stays the latest. Fix, run the failed jobs '
                               f'again on GitHub ({runs[0]["url"]}), then run this again.')
                return
        time.sleep(30)
    raise Stop(f'{repo.name}: the CI did not end in {WAIT // 60} minutes. Look at it, then run this again.')


def publish(repo: Repo, tag: str, version: str, go: bool) -> None:
    if complete(repo, tag, version):
        print(f'  {repo.name}: {tag} is already the latest release, with its files')
        return
    text = notes(repo, version)
    if release(repo, tag) is None:
        print(f'  {repo.name}: publishing {tag} as a pre-release')
        if not go:
            return
        run('gh', 'release', 'create', tag, '-R', repo.slug, '--target', 'main', '--prerelease',
            '--title', f'{repo.name} {version}', '--notes', text)
    else:
        print(f'  {repo.name}: {tag} is already published')
        if not go:
            return
    wait_for_ci(repo, tag)
    if not complete(repo, tag, version):
        raise Stop(f'{repo.name}: the CI passed but {tag} is not the latest release with all its files '
                   f'({", ".join(a.format(version) for a in repo.assets)}).')
    print(f'  {repo.name}: {tag} is the latest release')


def answers(url: str) -> bool:
    try:
        with urllib.request.urlopen(urllib.request.Request(url, method='HEAD'), timeout=30) as reply:
            return reply.status == 200
    except (urllib.error.URLError, TimeoutError):
        return False


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    parser.add_argument('version', help='the new version, such as 0.2.0')
    parser.add_argument('--go', action='store_true', help='do it; without it, only check and say')
    args = parser.parse_args()
    version, go, tag = args.version, args.go, f'v{args.version}'
    if not re.fullmatch(r'\d+\.\d+\.\d+', version):
        parser.error('the version is three numbers, such as 0.2.0')
    step = iter(range(1, 6))
    try:
        print(f'{next(step)}/5 Checks')
        run('gh', 'auth', 'status')
        for repo in ORDER:
            check_clone(repo)
            if key(version) < key(current(repo)):
                raise Stop(f'{repo.name} is already at {current(repo)}: {version} is lower')
            notes(repo, version)
        newer = [repo for repo in ORDER if key(version) > key(current(repo))]
        if not newer and all(complete(repo, tag, version) for repo in ORDER):
            print(f'Nothing to do: {version} is out in both repositories.')
            return 0

        print(f'{next(step)}/5 Version {version}')
        for repo in ORDER:
            if write_version(repo, version, go) and go:
                run('git', 'add', '--all', cwd=repo.folder)
                run('git', 'commit', '--quiet', '--message', f'Version {version}', cwd=repo.folder)
            if go:
                run('git', 'push', '--quiet', 'origin', 'main', cwd=repo.folder)
        if not newer:
            print('  already written')

        for repo in ORDER:
            print(f'{next(step)}/5 Release of {repo.name}')
            publish(repo, tag, version, go)

        print(f'{next(step)}/5 Download links')
        if go:
            for repo in ORDER:
                for name in repo.links:
                    url = f'https://github.com/{repo.slug}/releases/latest/download/{name}'
                    if not answers(url):
                        raise Stop(f'no answer from {url}')
                    print(f'  ok {url}')
    except Stop as stop:
        print(f'\nStopped: {stop}', file=sys.stderr)
        return 1
    print(f'\n{version} is out.' if go else '\nNothing was changed. Add --go to do it.')
    return 0


if __name__ == '__main__':
    sys.exit(main())
