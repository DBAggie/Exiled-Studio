# What CI runs

The maintainer decided this on 2026-12-01 to make CI faster: "Can we streamline the ci tests so they do not take so long to complete? This may mean removing some ci tests in favor of doing those checks locally before pushing to github". The maintainer's choices:
- the Windows checks run locally and on the push to `dev`;
- the packages and the e2e run on the push to `dev`, or on a PR labelled `full-ci`.

## Why it was slow
#190's last passing run took 21.5 minutes for 28 jobs. Three things made up most of that time:
- The macOS Rust job waited up to 14 minutes for a runner, and the final compare job waited for it.
- Nine Windows jobs and two macOS jobs per pull request crowded the account's concurrent runners, so many jobs started 4 to 6 minutes late.
- The engine's CLI was built 11 times per run.

## The runs
`.github/scripts/ci-plan.py` decides each run's scope; its tests are `test_ci_plan.py`, run by the `plan` job.

| Event | Linux | Windows | macOS | Packages and e2e |
|---|---|---|---|---|
| Pull request | yes | no, checked locally | no | no |
| Pull request labelled `full-ci` | yes | yes | no | yes |
| Push to `dev` (after a merge) | yes | yes | no | yes |
| Push to `experimental` or `main` | yes | yes | yes (best effort, ADR-001) | yes |
| Weekly (Tuesday 05:41 UTC) and by hand | yes | yes | yes | yes |

- **Docs-only pull requests.** A PR that changes only Markdown outside the source trees (`crates/`, `tools/`, `ui/`, `fuzz/`, `site/`, `.github/`) skips every build job. `ci-ok` passes with them skipped. Markdown inside a source tree counts as code: the assistant's prompt is compiled in.
- **Cross-platform comparisons.** `dto cross-platform` and `oracle cross-platform` compare Windows with Linux, so they run when Windows runs.
- **One CLI build per platform.** The `cli` job builds `loom-parity-cli` once per platform. The round-trip, oracle, and compare jobs download it.
- **Unchanged:** the two required checks (`ci-ok`, `PR evidence`), the oracle's fixture selection and the `oracle-full` label, and the fuzz workflow (it runs when a PR changes the fuzz targets, and weekly).

## Before every push
```sh
sh tools/ci/local-checks.sh            # everything
sh tools/ci/local-checks.sh --quick    # without the round-trip and the oracle
```

The script runs the checks a Windows CI job would. Logs go to `out/local-checks/`. It runs:
- fmt and clippy;
- the workspace tests, plus the real-bundle tests when `LOOM_BUNDLE_DIR` is set;
- the wasm build and the divergence register;
- the round-trip;
- the oracle on the fixtures a pull request would run;
- the frontend.

The workstation is Windows, so a Windows break shows up here before the push. The push to `dev` checks it again in CI.

## Releases are still gated on both platforms
ADR-001 makes Windows and Linux release gates. Every release comes from `dev` through `experimental` or `main`, and the push to each of those runs the full set on both platforms. A Windows break that slips past a PR fails `dev`'s run before any release.
