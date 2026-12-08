#!/usr/bin/env python3
"""L125: a PR that changes only `scenarios/` must not close an Issue.

Usage: spec_only.py <base>; the PR body is in $PR_BODY, the changed files are `git diff --name-only <base> HEAD`.
"""
import os
import re
import subprocess
import sys

CLOSES = re.compile(
    r'\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?):?\s+'
    r'(?:https://github\.com/[\w.-]+/[\w.-]+/issues/|[\w.-]+/[\w.-]+#|#)(\d+)',
    re.IGNORECASE)


def closed_issues(body):
    return CLOSES.findall(body or '')


def only_scenarios(files):
    return bool(files) and all(f.startswith('scenarios/') for f in files)


def violation(files, body):
    """The message that fails the PR, or None."""
    issues = closed_issues(body)
    if only_scenarios(files) and issues:
        numbers = ', '.join('#' + n for n in issues)
        return (f'This PR changes only scenarios/ files but its body closes {numbers}. Merging would close an Issue '
                'whose code is not built. Write "Refs #N" instead of Closes, Fixes or Resolves.')
    return None


def main(base):
    files = subprocess.run(['git', 'diff', '--name-only', base, 'HEAD'], check=True, capture_output=True,
                           text=True).stdout.split()
    message = violation(files, os.environ.get('PR_BODY', ''))
    if message:
        print(f'::error::{message}')
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1]))
