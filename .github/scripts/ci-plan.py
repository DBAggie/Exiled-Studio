"""What a CI run covers (maintainer decision 2026-12-01, `docs/release/ci.md`).

usage: python -I ci-plan.py <event> <ref> <base-ref> <labels-json>
Writes GitHub step outputs (key=value lines) to stdout:

  code     "true" unless a pull request changes only Markdown outside the source trees
  full     "true" for a push, a schedule, a manual run, or a pull request labelled `full-ci`
  os       the platforms of the two-platform jobs, as JSON: Linux on a pull request,
           Linux and Windows otherwise (Windows is checked on the workstation before a push,
           `tools/ci/local-checks.sh`)
  pkg_os   the same for the jobs pinned to Ubuntu 24.04 (packages)
  rust_os  `os`, plus macOS for a push to main or experimental, the weekly run, and a manual
           run (ADR-001: macOS best effort)
"""
import json
import subprocess
import sys

SOURCE_TREES = ('crates/', 'tools/', 'ui/', 'fuzz/', 'site/', '.github/')


def changed_files(base):
    """Files a pull request changes against its base, or None when git cannot tell."""
    try:
        out = subprocess.run(['git', 'diff', '--name-only', f'origin/{base}...HEAD'],
                             capture_output=True, text=True, check=True).stdout
    except (OSError, subprocess.CalledProcessError):
        return None
    return [f for f in out.split('\n') if f]


def docs_only(files):
    """Markdown outside the source trees only: no build, test, or oracle can read it."""
    return bool(files) and all(f.endswith('.md') and not f.startswith(SOURCE_TREES) for f in files)


def plan(event, ref, base, labels):
    pr = event == 'pull_request'
    full = not pr or 'full-ci' in labels
    files = changed_files(base) if pr else None
    code = not (pr and files is not None and docs_only(files))
    linux, windows = 'ubuntu-latest', 'windows-latest'
    os_list = [linux, windows] if full else [linux]
    pkg = ['ubuntu-24.04', windows] if full else ['ubuntu-24.04']
    mac = event in ('schedule', 'workflow_dispatch') or (
        event == 'push' and ref in ('refs/heads/main', 'refs/heads/experimental'))
    rust = os_list + (['macos-latest'] if mac else [])
    return {'code': str(code).lower(), 'full': str(full).lower(), 'os': json.dumps(os_list),
            'pkg_os': json.dumps(pkg), 'rust_os': json.dumps(rust)}


def main():
    event, ref, base, labels = sys.argv[1:5]
    try:
        labels = json.loads(labels) or []
    except json.JSONDecodeError:
        labels = []
    for k, v in plan(event, ref, base, labels).items():
        print(f'{k}={v}')


if __name__ == '__main__':
    main()
