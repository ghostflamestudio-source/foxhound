# Foxhound CPU Headroom — development checklist and AI handover

Last updated: 2026-12-02. This is the living project record for the performance branch. Read it at the beginning of every coding session (ChatGPT, Qwen, Codex or human). Update it before ending a session or handing work over. Do not depend on previous chat history.

## 1. Mission and scope

Improve the open-source Foxhound compatibility layer's CPU efficiency, frame pacing and memory overhead on ordinary gaming PCs. Preserve correct rendering and native title parallelism. Reduce work per frame before adding workers; use spare GPU capacity only where measured beneficial. Test using synthetic or otherwise authorized workloads; respect upstream licensing, asset policy and third-party rights. Do not add game binaries, proprietary assets, title-specific bypasses, credentials or unreviewed executables.

Target machine:
- Intel Core i5-11400F: 6 physical cores / 12 logical processors, AVX2.
- NVIDIA RTX 3060 12 GB; 32 GB system RAM; 1080p display.
- Goal: stable 30 rendered FPS, ideally more when affordable, with approximately 25–30% aggregate CPU headroom and sufficient GPU/RAM headroom for OBS and VTuber software.
- 30 FPS means 33.33 ms frame time. Measure p95/p99 frame times and CPU time/frame, not only average FPS or total CPU percentage. Generated frames do not count toward rendered FPS.
- These are targets, not measured achievements or guarantees. The user's earlier ~4 FPS observation was on another launcher/build, not a Foxhound baseline.

## 2. Repository and working rules

- Fork: https://github.com/ghostflamestudio-source/foxhound
- Upstream: https://github.com/readmet3xt-lab/foxhound
- Work on `performance/cpu-headroom`; leave `main` untouched unless the owner explicitly approves merging.
- Starting upstream revision: `4114bdccdae9b98bcd95d991dd0c193a959fd694`.
- Check current branch, status, commit history and upstream changes before editing. Read relevant source, tests and any nested agent instructions; verify symbols against the actual revision.
- Use small, reversible commits. Never force-push, silently discard work, blindly merge other forks, or weaken synchronization to gain FPS.
- Prefer opt-in experimental changes with a known-good fallback. One variable/change per A/B comparison. Preserve upstream license notices.
- Do not claim a build, test, performance gain or fix unless actually verified; distinguish code inspection, synthetic tests, Windows builds and real workload measurements.
- Keep captures/logs local or sanitize them before publication. Public repository: no private data, local personal paths, or proprietary material.

## 3. Architecture and current findings

Foxhound executes x64 code natively, implements console platform services and maps its D3D12 variant to PC D3D12; shaders translate from RDNA2 to DXIL. It is not currently a native Vulkan backend. Faster Vulkan results observed in other projects are a motivation to research later, not evidence that replacing this backend will fix CPU overhead.

| Source / symbol | Observation | Candidate investigation |
| --- | --- | --- |
| `crates/victory-gpu/src/queue/behind.rs` / `step` | Ordered scheduler has a single caller | Identify genuinely serial dependency work vs preparation that can overlap |
| `crates/victory-gpu/src/host.rs` / `Batch::add`, `copy_spans_steps`, `front_spans`, `written_spans`, `flush_one` | Covering intervals merge requests per copy; ahead-of-write and flush paths depend on that model | Measure sparse coverage first; any redesign must preserve same-copy ordering, alias/write boundaries, and dirty tracking |
| `host.rs` / `refresh_front`, `GAPS` | Existing diagnostic compares covering spans with ranges joined within 64 KiB | Parse actual reports; coverage is not bytes copied or time saved |
| `host.rs` / `journal_short` | Existing experimental journal lock-duration setting; source comments report helper waits of 2.5–4.8 ms on 2026-12-01 | Test existing switch independently before redesigning locks |
| `crates/victory-gpu/src/shadow.rs` / `wide_threads`, `wide`, `workers` | Existing worker pool; default four helpers on 12 logical processors; spinning/prewarming can compete with title threads | Measure worker counts and work granularity before adding threads |
| `crates/victory-gpu/src/watch.rs` | Shared write tracking, guards and memory aliases | Profile lock contention and preserve alias correctness |
| `crates/victory-gpu/src/resource.rs` / `let_go_idle` | Eviction candidate processing may become costly under memory pressure | Profile before proposing incremental eviction |
| `host.rs` / submission ownership | Shared lock protects memory snapshots and GPU-written ranges | Long-term research only; do not remove lock without ownership/dependency redesign |

Earlier developer profiles indicated resource refresh, memory tracking and driver overhead as significant costs; exact breakdown depends on revision, hardware and scene. Existing command translation and memory helpers already use parallelism. Do not assume the entire title/engine is single-threaded. Do not assume more threads, a lower resolution or a Vulkan rewrite necessarily helps.

## 4. Master checklist

### Phase A — foundation and reproducibility
- [x] Fork upstream into owner account.
- [x] Create isolated performance branch.
- [x] Inspect relevant scheduler, memory and worker source.
- [x] Add diagnostic analyzer, experiment README and unit tests under `tools/cpu-headroom/`.
- [x] Create this persistent handover/checklist.
- [x] Re-run Python tests on byte-identical copies of the current branch and record output.
- [x] Verify Rust toolchain, workspace build instructions, diagnostic features and Windows prerequisites against the pinned source (documented; actual Windows availability pending).
- [ ] Build an unchanged baseline on Windows; record toolchain, commit, driver and settings.
- [ ] Establish repeatable authorized benchmark workload and capture frame times, CPU, GPU, memory and thread data.
- [ ] Capture GAPS diagnostics and analyze actual coverage; compare diagnostics-off runs for overhead.
- [ ] Establish capture-off and capture-on baseline; store sanitized measurements.

### Phase B — first performance experiments (current priority)
- [ ] Test existing journal-lock switch and 2/3/4/6 memory-worker settings one at a time; record actual settings, correctness and CPU time/frame.
- [ ] Decide whether sparse intervals are justified by measured coverage, copy volume and refresh cost; if not, record why and skip.
- [x] Design offline bounded interval planning and synthetic tests for sparse, adjacent, overlapping, empty and overflow cases.
- [ ] Design and validate write-interleaved and alias/dependency cases before engine integration.
- [ ] Implement and benchmark an isolated interval-planning prototype only after evidence supports it.
- [ ] If justified, integrate with the full refresh/flush/ahead/write model behind a disabled-by-default switch; preserve same-copy update ordering.
- [ ] Investigate adaptive worker scheduling, small-job inline execution and queue wake-up overhead; avoid oversubscription.
- [ ] Compare correctness, rendered FPS, CPU work/frame, p95/p99 and memory; keep only changes that meet acceptance criteria.

### Phase C — further measured bottlenecks
- [ ] Profile descriptor preparation, journal/guard contention and remaining serialized work.
- [ ] Investigate incremental texture eviction if long-session profiles justify it.
- [ ] Investigate redundant memory copies, batching, cache reuse and GPU-side operations if measurements justify them.
- [ ] Consider per-submission ownership and dependency-aware preparation only after establishing correctness invariants.
- [ ] Investigate rendering resolution/upscaling using existing supported features; compare GPU-limited and CPU-limited cases.
- [ ] Evaluate Vulkan as a separate research project only if evidence warrants the cost; no backend rewrite in the initial phase.

### Phase D — validation and release
- [ ] Run Rust tests, Windows build, relevant lint/format checks and repeatable regression benchmarks.
- [ ] Test multiple workloads and long sessions; check output correctness, memory growth, stutter, hangs and crashes.
- [ ] Validate streaming headroom with OBS and VTuber software; record dropped/skipped frames.
- [ ] Document final changes, measured gains, regressions, hardware coverage, known limits and rollback instructions.
- [ ] Prepare reviewable PR; merge/release only after owner approval and validation.

## 5. Benchmark and acceptance protocol

Read [experiment 01 instructions](tools/cpu-headroom/README.md). Use consistent workload, driver, warmed caches, render settings, FPS cap, capture conditions and duration. Include uncapped measurements where needed to reveal bottlenecks and capped 30 FPS measurements for headroom. Repeat each case at least three times when practical. Compare like-for-like results; report median and variation. Keep frame generation off for rendered performance comparisons.

Record: revision, toolchain, driver, hardware, switches, workload identifier, duration, rendered FPS, median/p95/p99 frame time, CPU time/frame, per-thread CPU utilization and wait times, GPU frame time/utilization, VRAM, working set/commit memory, and capture dropped/skipped frames if relevant.

Acceptance: no known correctness regressions or crashes; measurable improvement beyond run-to-run noise in targeted metric; no material unexplained degradation in other metrics. Headroom at the same output quality and rendered FPS matters more than peak FPS. If a change fails, revert or leave disabled and record the evidence. Never trade correctness for benchmark gains.

## 6. Session log and current handover

| Date | Work | Verification/status |
| --- | --- | --- |
| 2026-12-02 | Branch created from upstream; roadmap `a6159728` | GitHub branch/commit verified |
| 2026-12-02 | Analyzer `e6a17267`; unit tests `b77e1bcc` | Three files committed; prior session reported 3 passing local tests; rerun current checkout |
| 2026-12-02 | Added this persistent checklist | Documentation only; no engine changes |
| 2026-12-02 | Offline range model `72548f21`, tests `35056713`, build guide `581ae31b` | Python 3.13.5, `python -m unittest -v`: 9/9 passed on files verified byte-identical to GitHub blobs (including 1,000 randomized range cases). No Rust or Windows tests run: Linux environment has no rustc/cargo or D3D12. |

| 2026-12-02 | Engine experiment `c2c914b7`: `shadow.rs` worker queue batch count, opt-in `VICTORY_WIDE_BATCH_COUNT=1`; concurrent exactly-once regression test | Reviewed committed diff; Rust build and tests pending. No performance measured. |
| 2026-12-02 | Windows validation workflow `d5085410`; internal [draft PR #1](https://github.com/ghostflamestudio-source/foxhound/pull/1); A/B instructions `b0574162` | Configured both switch states, diagnostics and distribution builds. No workflow runs returned when queried after opening PR; Actions may require enabling. No Rust tests or package verified. |

**Current task:** Phase A — build the unchanged baseline on Windows and collect profiling evidence. Read [BASELINE.md](tools/cpu-headroom/BASELINE.md) for verified build commands and recording template. The offline Python interval model is a reference only: it has no engine integration and cannot establish GPU write/alias correctness or runtime speedups. No real GAPS log, Windows build, or target-machine measurements yet. Next actionable task: validate the Windows CI run (both worker switch states, package build) before target-machine baseline testing. The worker queue experiment does not alter resource dependencies, but needs concurrent correctness validation and a measured A/B comparison. Leave the switch disabled for baseline. Until actual GAPS data are available, do not select or integrate a sparse refresh policy.

## 7. Required end-of-session update

Before handing off, update the checklist and append a dated entry including:
- What was changed, exact file/symbol names, commit SHA or pending diff.
- Commands actually run and results (pass/fail/not run; include reason).
- Actual measurements and comparison baseline, or explicitly "not measured".
- Open problems, correctness risks, rejected approaches and why.
- Exactly one recommended next task and any prerequisites/blockers.

For a new AI session: read this file, then the experiment README and latest branch diff. Confirm current state from Git rather than assuming this file is up to date. Resume the first actionable unchecked item, update the record as work proceeds, and preserve all existing progress.
