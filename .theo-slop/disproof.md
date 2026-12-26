# Stage 2 independent disproof

Reviewed commit `cb4cb42b9546cfd51d636756a6a11bc0c8f7841a`.

**3 survived, 5 disproved, 0 vetoed**

The totals cover the eight audit.json findings. Performance and CI leads are assessed separately below. Disproved means the proposed change failed the acceptance criteria, even when its premise was accurate.

Cargo.toml defines only the gitcat binary. Private modules expose no downstream Rust library symbols. The Makefile and integration tests consume the CLI. Preserve flags, help, output order, field types and omissions, path encoding, display layout, exit codes and closed-pipe behavior.

Rust 1.100.1 cargo test --locked passed all 5 unit and 13 integration tests. Temporary Unix indexes reproduced two identical decoded TrackedFiles strings with count 2 and distinct table labels. Conflict counts were 3 in both full and summary JSON. Summary omitted TrackedFiles. Both tables showed PreviewRepository.

No fixed or victim sleeps in source or tests. Child waits synchronize actual Git and CLI completion. Workflow timeouts remain intact. No workflow or actions.lock changes.

## Audit findings

### 1. Distinct index paths collide in JSON (survived)

src/repository.rs:131-133,160-173 and src/main.rs:248-265

Git returned two distinct NUL records for hex ff and 22 5c 33 37 37 22. The former becomes a quoted octal string and the latter already is that UTF-8 string. JSON serialization escapes both identically. A consumer using strings as keys loses one entry. The Unix filename test covers each encoding separately. README.md:77-79 promises both spellings, so preserve the default schema and bytes. Any lossless representation needs separate opt-in design.

### 2. Width assertion (disproved)

src/output.rs:214-219 and tests/preview_cli.rs:139-195

Zero or one line passes windows(2), but the two-line fixture exercises display widths of 4 and 2 and catches mispadding. The Unix CLI test requires Japanese and other path labels, unwraps the first line and checks every width. Missing all table output fails there. The unit test has a blind spot, but no observed output defect or infallible test justifies churn.

### 3. Unreachable generic text formatter (survived)

src/main.rs:243-274 and src/output.rs:26-33,57-94,198-211

The only render call passes the same format that constructed the response. Text always carries Some(render_text(...)), even for summary and an empty index. Only JSON and table carry None. The email fixture calls text directly and meaningfully tests it, but no CLI path can use that fallback or its line helper. Preserve the tree, counts, README and shared scalar helpers.

### 4. Unreachable recursive table paths (survived)

src/main.rs:71-81,254-267 and src/output.rs:114-189

The sole table root is a serialized report object. Counts, name and nullable README are scalars. Even JSON-looking README content stays a string. TrackedFiles is omitted or a string array, including the empty array which passes all(is_scalar). No field triggers recursion, so array and scalar roots are unreachable too. Keep flat arrays, empty cells, multiline display and Unicode alignment. The Review unit fixture is also flat.

### 5. Serialization adapter (disproved)

src/main.rs:215-217,255 and src/error.rs:10-16

The adapter converts serde_json errors to Other with exit 255. It runs for JSON and table. The /dev/full test covers a later write failure. Inlining merely relocates error handling and has no demonstrated benefit.

### 6. Second tracked record scan (disproved)

src/repository.rs:56-60,103-120 and tests/preview_cli.rs:251-285,321-355

The second scan is real. Collection and counting use the same nonempty records after Git deduplication. Summary skips collection and still requires counting. Four conflict stages yielded three paths, including both overlap and overlap/child. No count discrepancy or measured 1.5x gain supports changing this code.

### 7. Repeated Git setup (disproved)

tests/preview_cli.rs:221-232,398-409

Both calls use the same local identity, but one produces a gitlink target and the other seeds a filtered clone. The existing TempDir::git already isolates both. Extracting the argument list saves no process or wait and fixes no fixture failure.

### 8. Fixed title input (disproved)

src/grammar.rs:7-18,112-115 and src/main.rs:270-274

The two grammar assertions use different inputs. Production computes PreviewRepository once per invocation, including JSON and text. The table consumes that exact title. A literal substitution is an unmeasured micro-optimization and would displace tested behavior.

## Supplementary leads

### 10wh. Table row allocation (survived)

src/output.rs:110-112,147-157 formats two padded cells and another row per line. Recomputing the 12 paired log ratios in 10wh.md gives a 2.2634x geometric mean and 1.7652x lower 95% paired t bound. Three individual pairs missed 1.5x. The aggregate clears the threshold only for the measured 128-column README with 300,000 short lines. Fixed AB order can bias timing. This is an independent calculation from recorded data. The temporary B binary was unavailable for rerun. Preserve display widths, continuation keys, separators and final newlines. ASCII equivalence alone does not establish Unicode correctness.

### ci-cache. Dependency cache (disproved)

ci.yml:15-22 runs Clippy and tests sequentially. The single local comparison in ci-wins.md saves 11.42 seconds gross but omits restore and upload. baseline.json warm runs reuse even the workspace build. Neither establishes a net hosted gain.

### ci-concurrency. Cancel superseded runs (disproved)

ci.yml:2-13 includes PRs and master pushes. No overlap frequency or saved time was measured. Cancellation changes which runs finish.

### release-cross. Prebuilt cross (disproved)

release.yml:151-189 installs cross in two separate target jobs. No compatible verified artifact or measured saving was supplied. Keep all five targets and distinct release checks.
