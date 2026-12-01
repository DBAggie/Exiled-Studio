"""Tests of ci-plan.py: python3 -m unittest discover -s .github/scripts -p 'test_ci_plan.py'"""
import importlib.util
import json
import os
import unittest
from unittest import mock

spec = importlib.util.spec_from_file_location('ci_plan', os.path.join(os.path.dirname(__file__), 'ci-plan.py'))
ci_plan = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ci_plan)


class Plan(unittest.TestCase):
    def run_plan(self, event, files=None, labels=(), ref='refs/pull/1/merge'):
        with mock.patch.object(ci_plan, 'changed_files', return_value=files):
            return ci_plan.plan(event, ref, 'dev', list(labels))

    def test_a_pull_request_runs_linux_only(self):
        p = self.run_plan('pull_request', ['crates/loom-calc/src/lib.rs'])
        self.assertEqual(p['code'], 'true')
        self.assertEqual(p['full'], 'false')
        self.assertEqual(json.loads(p['os']), ['ubuntu-latest'])
        self.assertEqual(json.loads(p['rust_os']), ['ubuntu-latest'])

    def test_the_full_ci_label_adds_windows_and_the_packages(self):
        p = self.run_plan('pull_request', ['ui/src/App.tsx'], labels=['full-ci'])
        self.assertEqual(p['full'], 'true')
        self.assertEqual(json.loads(p['os']), ['ubuntu-latest', 'windows-latest'])
        self.assertEqual(json.loads(p['pkg_os']), ['ubuntu-24.04', 'windows-latest'])

    def test_markdown_outside_the_source_trees_skips_the_build(self):
        p = self.run_plan('pull_request', ['docs/plan/ACTION-PLAN.md', 'CLAUDE.md', 'dev/active/x/tasks.md'])
        self.assertEqual(p['code'], 'false')

    def test_markdown_inside_a_source_tree_is_code(self):
        # The assistant's system prompt is compiled in (include_str!).
        p = self.run_plan('pull_request', ['crates/loom-integrations/prompts/assistant.v1.md'])
        self.assertEqual(p['code'], 'true')

    def test_a_docs_json_file_is_code(self):
        # The slice and the divergence register under docs/ are read by tests.
        p = self.run_plan('pull_request', ['docs/parity/divergence-register.json'])
        self.assertEqual(p['code'], 'true')

    def test_an_unknown_diff_runs_everything_a_pull_request_runs(self):
        p = self.run_plan('pull_request', None)
        self.assertEqual(p['code'], 'true')

    def test_a_push_to_dev_runs_windows_without_macos(self):
        p = self.run_plan('push', ref='refs/heads/dev')
        self.assertEqual(p['full'], 'true')
        self.assertEqual(json.loads(p['rust_os']), ['ubuntu-latest', 'windows-latest'])

    def test_main_experimental_weekly_and_manual_runs_add_macos(self):
        for event, ref in (('push', 'refs/heads/main'), ('push', 'refs/heads/experimental'),
                           ('schedule', 'refs/heads/main'), ('workflow_dispatch', 'refs/heads/dev')):
            p = self.run_plan(event, ref=ref)
            self.assertIn('macos-latest', json.loads(p['rust_os']), (event, ref))


if __name__ == '__main__':
    unittest.main()
