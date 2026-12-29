#!/usr/bin/env python3
"""Exercise real complete Git diffs, conservative boundaries and workflow wiring."""
import importlib.util
import json
import os
import re
from unittest import mock
import pathlib
import subprocess
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location('ci_changes', pathlib.Path(__file__).with_name('ci_changes.py'))
CI = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CI)


class ChangesTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.repo = pathlib.Path(self.temp.name)
        self.git('init', '-q')
        self.git('config', 'user.email', 'ci-test@example.invalid')
        self.git('config', 'user.name', 'CI range test')
        for name in CI.DOCS_ONLY:
            self.write(name, 'before\n')
        self.base = self.commit()

    def git(self, *args):
        return subprocess.check_output(['git', *args], cwd=self.repo, stderr=subprocess.PIPE).decode('utf-8', errors='strict').strip()

    def write(self, name, data):
        p = self.repo / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(data, encoding='utf-8')

    def commit(self):
        self.git('add', '--all')
        self.git('commit', '-qm', 'fixture')
        return self.git('rev-parse', 'HEAD')

    def result(self, head, name='pull_request', **extra):
        event = ({'pull_request': {'base': {'sha': self.base}, 'head': {'sha': head}}}
                 if name == 'pull_request' else {'before': self.base, 'after': head})
        event.update(extra)
        return CI.classify(self.repo, name, event)['mode']

    def test_all_eight_reviewed_summaries_pr_and_push(self):
        for name in CI.DOCS_ONLY:
            self.write(name, 'after\n')
        head = self.commit()
        self.assertEqual(self.result(head), 'docs')
        self.assertEqual(self.result(head, 'push'), 'docs')

    def test_mixed_change_and_complete_range_past_300_paths(self):
        for n in range(310):
            self.write(f'docs/extra-{n:03}.md', 'before\n')
        self.write('zz-runtime.rs', 'before\n')
        self.base=self.commit()
        self.write('docs/STATUS.md', 'after\n')
        for n in range(310):
            self.write(f'docs/extra-{n:03}.md', 'after\n')
        self.write('zz-runtime.rs', 'changed\n')
        head=self.commit()
        extra={f'docs/extra-{n:03}.md' for n in range(310)}
        with mock.patch.object(CI, 'DOCS_ONLY', CI.DOCS_ONLY | extra):
            result=CI.classify(self.repo, 'push', {'before': self.base, 'after': head})
            self.assertEqual(result['mode'], 'full')
            self.assertEqual(result['changed_paths'], 312)

    def test_every_unknown_boundary_is_full(self):
        for name in ['README.md', 'CONTRIBUTING.md', 'docs/runtime.md', 'docs/data.json',
                     '.github/workflows/ci.yml', 'tools/ci_changes.py', 'crates/core.rs',
                     'docs/Überblick.md', 'docs/a\nb.md']:
            with self.subTest(name=name):
                self.write(name, 'new\n')
                self.assertEqual(self.result(self.commit()), 'full')
                self.git('reset', '--hard', self.base)

    def test_delete_and_rename_are_full_even_between_allowed_paths(self):
        (self.repo/'docs/STATUS.md').unlink()
        self.assertEqual(self.result(self.commit()), 'full')
        self.git('reset', '--hard', self.base)
        self.git('mv', '-f', 'docs/STATUS.md', 'docs/next-agent-handoff.md')
        self.assertEqual(self.result(self.commit()), 'full')

    def test_mode_change_and_symlink_are_full(self):
        p = self.repo/'docs/STATUS.md'
        p.chmod(0o755)
        self.assertEqual(self.result(self.commit()), 'full')
        self.git('reset', '--hard', self.base)
        p.unlink();p.symlink_to('../README.md')
        self.assertEqual(self.result(self.commit()), 'full')

    def test_missing_zero_noncommit_empty_and_newbranch_fail_closed(self):
        for head in ['0'*40, 'f'*40, 'HEAD', '', self.base, self.git('rev-parse', 'HEAD^{tree}')]:
            self.assertEqual(self.result(head), 'full')
        self.write('docs/STATUS.md', 'after\n');head=self.commit()
        self.assertEqual(self.result(head, 'push', created=True), 'full')
        self.assertEqual(self.result(head, 'push', deleted=True), 'full')
        for event in [{}, None, [], {'pull_request': {'base': {}}}]:
            self.assertEqual(CI.classify(self.repo, 'pull_request', event)['mode'], 'full')
        self.assertEqual(CI.classify(self.repo, 'workflow_dispatch', {})['mode'], 'full')

    def test_no_pr_merge_base_substitution(self):
        self.write('runtime.rs', 'base-only change\n');base2=self.commit()
        self.git('checkout', '-qb', 'head-branch', self.base)
        self.write('docs/STATUS.md', 'after\n');head=self.commit()
        event={'pull_request': {'base': {'sha': base2}, 'head': {'sha': head}}}
        self.assertEqual(CI.classify(self.repo, 'pull_request', event)['mode'], 'full')

    def test_invalid_utf8_path_is_full(self):
        # APFS rejects this byte before Git sees it. Create a real Git tree
        # with just this extra path, without checking it out on the host.
        path = b'bad-\xff.md'
        entries = subprocess.check_output(['git', 'ls-tree', '-z', self.base], cwd=self.repo)
        blob = self.git('rev-parse', 'HEAD:docs/STATUS.md').encode('ascii')
        tree = subprocess.check_output(
            ['git', 'mktree', '-z'], cwd=self.repo,
            input=entries + b'100644 blob ' + blob + b'\t' + path + b'\0',
        ).decode('ascii').strip()
        head = self.git('commit-tree', tree, '-p', self.base, '-m', 'invalid path')
        changed = subprocess.check_output(
            ['git', 'diff', '--name-only', '-z', self.base, head], cwd=self.repo)
        self.assertEqual(changed, path + b'\0')
        self.assertEqual(self.result(head), 'full')

    def workflow(self):
        path=pathlib.Path(__file__).resolve().parents[1]/'.github/workflows/ci.yml'
        return path.read_text(encoding='utf-8')

    def jobs(self):
        parts=re.split(r'^  ([a-z-]+):\n',self.workflow().split('\njobs:\n',1)[1],flags=re.M)[1:]
        return dict(zip(parts[::2],parts[1::2]))

    def steps(self, job):
        return re.split(r'(?=^      - )',self.jobs()[job].split('    steps:\n',1)[1],flags=re.M)[1:]

    def test_every_job_asks_for_itself_and_waits_for_no_other(self):
        # A classifier of its own ran for 12 seconds, and every job queued a
        # second time behind it.
        jobs=self.jobs()
        self.assertEqual(set(jobs),{'light-checks','preflight-gate','test','engine-msvc','wasm-lab','demo','publish'})
        for name,job in jobs.items():
            self.assertEqual('    needs:' in job,name=='publish',name)
            if name=='publish':
                continue
            steps=self.steps(name)
            asks=next(i for i,step in enumerate(steps) if './.github/actions/what-to-test' in step)
            before=steps[:asks]
            self.assertIn('actions/checkout@v6',before[0])
            self.assertIn('fetch-depth: 0',before[0])
            self.assertLessEqual(len(before),2,name)
            self.assertIn('        id: what\n',steps[asks])
            self.assertNotIn(' if:',''.join(steps[:asks+1]))
            for step in steps[asks+1:]:
                if 'Require an answer' in step:
                    continue
                # An unanswered question has already failed the job, and an
                # empty mode starts nothing.
                self.assertRegex(step,r"(?m)^        if: \$\{\{ .*steps\.what\.outputs\.mode == 'full'",step)
            self.assertNotIn('continue-on-error',job)

    def test_what_to_test_fails_closed(self):
        action=(pathlib.Path(__file__).resolve().parents[1]/'.github/actions/what-to-test/action.yml').read_text(encoding='utf-8')
        self.assertIn('steps.label.outputs.mode || steps.validated.outputs.mode || steps.classify.outputs.mode',action)
        self.assertNotIn('continue-on-error',action)
        self.assertNotIn('|| true',action)

    def test_actual_required_gate_rejects_an_unknown_answer_and_build_failures(self):
        gate=self.jobs()['preflight-gate']
        self.assertIn('    name: Full preflight gate\n',gate)
        self.assertNotRegex(gate,r'(?m)^    if:')
        script=re.search(r'          case "\$CHANGE_MODE" in\n(?:          .*\n)+?          esac', gate).group()
        for mode in ['docs','full','none','','unknown']:
            result=subprocess.run(['bash','-e','-c',script],env=dict(os.environ,CHANGE_MODE=mode),stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            self.assertEqual(result.returncode==0,mode in ('docs','full'),mode)
        # In full mode every step of the preflight runs, and none may fail
        # quietly: the job, which is the required check, fails with it.
        steps=self.steps('preflight-gate')
        verdict=next(i for i,step in enumerate(steps) if script in step)
        self.assertEqual(verdict,2)
        self.assertNotIn(' if:',steps[verdict])
        heavy=steps[verdict+1:]
        self.assertGreater(len(heavy),4)
        for step in heavy:
            self.assertEqual(re.findall(r'^        if: (.*)$',step,re.M),["${{ steps.what.outputs.mode == 'full' }}"],step)
        self.assertIn('run: bash tools/preflight.sh --no-clippy --no-tests',heavy[-1])

    def test_a_cancelled_run_leaves_no_job_behind(self):
        # `always()` on a job ignores the cancelling: its jobs stayed queued for
        # hours, and the newest run of main behind them.
        self.assertEqual(re.findall(r'^    if: .*always\(\).*$',self.workflow(),re.M),[])

    def test_the_label_that_skips_ci_takes_one_runner(self):
        # The gate alone, which fails: nothing merges untested.
        for name,job in self.jobs().items():
            if name=='publish':
                continue
            skips="    if: ${{ !contains(github.event.pull_request.labels.*.name, 'ci:none') }}\n" in job
            self.assertEqual(skips,name!='preflight-gate',name)

    def test_a_closed_pull_request_ends_its_run_and_main_is_never_cancelled(self):
        text=self.workflow()
        self.assertIn("  group: ${{ github.workflow }}-${{ github.event.pull_request.number || github.ref }}\n",text)
        self.assertIn("  cancel-in-progress: ${{ github.event_name == 'pull_request' }}\n",text)
        self.assertTrue(text.startswith('name: CI\n'))
        close=(pathlib.Path(__file__).resolve().parents[1]/'.github/workflows/ci-close.yml').read_text(encoding='utf-8')
        self.assertIn('  group: CI-${{ github.event.pull_request.number }}\n  cancel-in-progress: true\n',close)
        self.assertIn('    types: [closed]\n',close)

    def test_closed_rest_pr_releases_only_its_own_queue(self):
        path = pathlib.Path(__file__).resolve().parents[1] / '.github/workflows/rest-api.yml'
        text = path.read_text(encoding='utf-8')
        self.assertIn('    types: [opened, synchronize, reopened, closed]\n', text)
        self.assertIn('  group: ${{ github.workflow }}-${{ github.event.pull_request.number || github.ref }}\n', text)
        self.assertIn("  cancel-in-progress: ${{ github.event_name == 'pull_request' }}\n", text)
        self.assertIn("  acceptance:\n    if: ${{ github.event.action != 'closed' }}\n", text)
        self.assertIn("  push:\n    branches: [main]\n", text)

    def test_native_matrix_preserves_protected_names(self):
        native=self.jobs()['test']
        self.assertIn('    name: Test (native)',native)
        self.assertIn('os: [ubuntu-latest, macos-latest]',native)
        artifact=next(step for step in self.steps('test') if 'actions/upload-artifact' in step)
        self.assertIn('always() &&',artifact)

    def test_cli_bad_event_json_outputs_full(self):
        event=self.repo/'event.json';event.write_text('{', encoding='utf-8')
        output=self.repo/'output'
        result=subprocess.check_output(['python3',str(pathlib.Path(CI.__file__).resolve()),
            '--repo',str(self.repo),'--event-name','push','--event-path',str(event),'--output',str(output)])
        self.assertEqual(json.loads(result)['mode'],'full')
        self.assertEqual(output.read_text(encoding='utf-8'),'mode=full\n')


if __name__ == '__main__':
    unittest.main()
