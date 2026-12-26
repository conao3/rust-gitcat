# CI execution time

## One measured opportunity

Cache compiled Cargo dependencies for the Linux check job. Key by OS, architecture,
Rust toolchain file and Cargo.lock. Exclude workspace outputs and incremental
state. Limit cache writes to trusted branch builds. Measure restore and upload
cost before enabling this in CI.

Codex Cloud wall seconds from Python perf_counter around each process, with
registry sources present in both cases. The first pass starts with an empty
target. The second follows `cargo clean -p conao3-gitcat`, retaining dependency
artifacts while forcing a workspace rebuild.

| Command | Empty | Dependencies present | Saved |
| --- | ---: | ---: | ---: |
| `cargo clippy --locked --all-targets -- -D warnings` | 8.777438 | 0.836515 | 7.940923 |
| `cargo test --locked` | 5.397946 | 1.918134 | 3.479812 |
| Total | 14.175384 | 2.754649 | 11.420735 |

Single comparison. The gross saving excludes queue time, network, cache
transfer and toolchain installation. Hosted runner net saving is unknown.

## Workflow coverage

- ci.yml has a 20 minute limit and no cache or PR concurrency group. Canceling
  superseded runs by PR number could save overlapping work. Keep master runs
  independent. Formatting, lint and tests serve different purposes.
- release.yml is manual and serialized. All jobs have timeouts. The two Linux
  cross jobs each compile cross from Git. Evaluate a pinned verified binary
  compatible with both targets. No measured saving assigned. The five builds
  target distinct platforms. Dry-run verification precedes the tag and publish
  uses separate permissions. Keep these checks separate.
- Neither workflow uses Nix, a single-job build cap or explicit dependency
  caching. All action references use release tags. No workflow edits.

WORKFLOW_ACTIONS_LOCK_NEEDED: no
