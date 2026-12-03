# Foxhound CPU Headroom — development checklist and AI handover

Last updated: 2026-12-02. This is the living project record for the performance branch. Read it at the beginning of every coding session (ChatGPT, Qwen, Codex or human). Update it before ending a session or handing work over. Do not depend on previous chat history.

## 1. Mission and scope

Improve the open-source Foxhound compatibility layer for console-like local gameplay on ordinary gaming PCs. Prioritize stable frame pacing, correct rendering, reliable texture streaming, input responsiveness and stability over maximum FPS. Preserve native title parallelism and reduce CPU/memory overhead. Reduce work per frame before adding workers; use spare GPU capacity only where measured beneficial. Test using synthetic or otherwise authorized workloads; respect upstream licensing, asset policy and third-party rights. Do not add game binaries, proprietary assets, title-specific bypasses, credentials or unreviewed executables.

Target machine:
- Intel Core i5-11400F: 6 physical cores / 12 logical processors, AVX2.
- NVIDIA RTX 3060 12 GB; 32 GB system RAM; 1080p display.
- Initial milestone: 720p output if necessary, targeting 30 rendered FPS with occasional dips to 25 FPS (40 ms); not a guarantee or final acceptance threshold.
- Primary goal: stable 30 rendered FPS at 1080p output, with visual quality comparable to Xbox Series S in equivalent authorized workloads. Use the Series S configuration as a starting point; DLSS/FSR are optional if they preserve acceptable image quality. No frame generation required.
- CPU/GPU headroom is a means to prevent stutter, not a fixed utilization target. Streaming, OBS and VTuber support are no longer project requirements (owner decision 2026-12-02).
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
- [x] Compile experimental Windows package and diagnostic engine in GitHub Actions; record validated revision and artifact.
- [ ] Establish a baseline on the target Windows PC with the experimental switch disabled; record driver, settings and build revision.
- [ ] Establish repeatable authorized benchmark workload and capture frame times, CPU, GPU, memory and thread data.
- [ ] Capture GAPS diagnostics and analyze actual coverage; compare diagnostics-off runs for overhead.
- [ ] Establish gameplay-only 1080p/30 FPS baseline, including texture loading, frame pacing and responsiveness; store sanitized measurements.

### Phase B — first performance experiments (current priority)
- [x] Implement opt-in worker queue count batching and pass targeted Windows tests with both switch states.
- [ ] Benchmark worker queue count batching on the target machine against its disabled state.
- [ ] Test existing journal-lock switch and 2/3/4/6 memory-worker settings one at a time; record actual settings, correctness and CPU time/frame.
- [ ] Decide whether sparse intervals are justified by measured coverage, copy volume and refresh cost; if not, record why and skip.
- [x] Design offline bounded interval planning and synthetic tests for sparse, adjacent, overlapping, empty and overflow cases.
- [ ] Design and validate write-interleaved and alias/dependency cases before engine integration.
- [ ] Implement and benchmark an isolated interval-planning prototype only after evidence supports it.
- [ ] If justified, integrate with the full refresh/flush/ahead/write model behind a disabled-by-default switch; preserve same-copy update ordering.
- [x] Implement a separate opt-in inline path for empty/single-piece batches in wide_each and wide_chunks; add coverage tests.
- [x] Validate inline-small and combined worker switch states in Windows CI.
- [ ] Benchmark both worker experiments on target hardware.
- [ ] Investigate adaptive worker scheduling and queue wake-up overhead; avoid oversubscription.
- [ ] Compare correctness, rendered FPS, CPU work/frame, p95/p99 and memory; keep only changes that meet acceptance criteria.

### Phase C — further measured bottlenecks
- [ ] Profile descriptor preparation, journal/guard contention and remaining serialized work.
- [x] Implement optional pending texture retirement allocation reuse and regression test; no eviction policy changes.
- [x] Validate texture retirement reuse in Windows CI.
- [ ] Measure texture retirement reuse if relevant.
- [ ] Investigate incremental texture eviction if long-session profiles justify it.
- [ ] Investigate redundant memory copies, batching, cache reuse and GPU-side operations if measurements justify them.
- [ ] Consider per-submission ownership and dependency-aware preparation only after establishing correctness invariants.
- [ ] Investigate rendering resolution/upscaling using existing supported features; compare GPU-limited and CPU-limited cases.
- [ ] Evaluate Vulkan as a separate research project only if evidence warrants the cost; no backend rewrite in the initial phase.

### Phase D — validation and release
- [ ] Run Rust tests, Windows build, relevant lint/format checks and repeatable regression benchmarks.
- [ ] Test multiple workloads and long sessions; check output correctness, memory growth, stutter, hangs and crashes.
- [ ] Validate console-like image quality, texture streaming, input responsiveness and sustained 30 FPS in representative authorized gameplay workloads, including transitions and long sessions.
- [ ] Document final changes, measured gains, regressions, hardware coverage, known limits and rollback instructions.
- [ ] Prepare reviewable PR; merge/release only after owner approval and validation.

## 5. Benchmark and acceptance protocol

Read [experiment 01 instructions](tools/cpu-headroom/README.md). Use consistent workload, driver, warmed caches, render settings, FPS cap and duration. Test gameplay without streaming or background capture. Include uncapped measurements only where needed to reveal bottlenecks; prioritize capped 30 FPS frame pacing at 1080p output. Repeat each case at least three times when practical. Compare like-for-like results; report median and variation. Keep frame generation off for rendered performance comparisons.

Record: revision, toolchain, driver, hardware, switches, workload identifier, duration, rendered FPS, median/p95/p99 frame time, CPU time/frame, per-thread CPU utilization and wait times, GPU frame time/utilization, VRAM, working set/commit memory, texture defects, freezes, crashes, visible stutter and input responsiveness. Record profile and render/output resolution separately.

Acceptance: no known correctness regressions or crashes; measurable improvement beyond run-to-run noise in targeted metric; no material unexplained degradation in other metrics. Stable 30 rendered FPS and visual correctness matter more than peak FPS. Investigate p95/p99 excursions above 33.33 ms rather than assuming average 30 FPS is sufficient. Do not accept missing textures, corrupted output or broken synchronization merely to meet the FPS target. If a change fails, revert or leave disabled and record the evidence. Never trade correctness for benchmark gains.

## 6. Session log and current handover

| Date | Work | Verification/status |
| --- | --- | --- |
| 2026-12-02 | Branch created from upstream; roadmap `a6159728` | GitHub branch/commit verified |
| 2026-12-02 | Analyzer `e6a17267`; unit tests `b77e1bcc` | Three files committed; prior session reported 3 passing local tests; rerun current checkout |
| 2026-12-02 | Added this persistent checklist | Documentation only; no engine changes |
| 2026-12-02 | Offline range model `72548f21`, tests `35056713`, build guide `581ae31b` | Python 3.13.5, `python -m unittest -v`: 9/9 passed on files verified byte-identical to GitHub blobs (including 1,000 randomized range cases). No Rust or Windows tests run: Linux environment has no rustc/cargo or D3D12. |

| 2026-12-02 | Engine experiment `c2c914b7`: `shadow.rs` worker queue batch count, opt-in `VICTORY_WIDE_BATCH_COUNT=1`; concurrent exactly-once regression test | Reviewed committed diff; Rust build and tests pending. No performance measured. |
| 2026-12-02 | Windows validation workflow `d5085410`; internal [draft PR #1](https://github.com/ghostflamestudio-source/foxhound/pull/1); A/B instructions `b0574162` | Configured both switch states, diagnostics and distribution builds. No workflow runs returned when queried after opening PR; Actions may require enabling. No Rust tests or package verified. |

| 2026-12-02 | [Windows validation run 46860714277](https://github.com/ghostflamestudio-source/foxhound/actions/runs/46860714277), revision `b0c4a1c0` | Success: Python 9/9, worker tests 5/5 in each switch state (one ignored per state), diagnostic and distribution builds, artifact 15594941120. |
| 2026-12-02 | [Standard CI run 46860714396](https://github.com/ghostflamestudio-source/foxhound/actions/runs/46860714396) | Both Clippy checks passed; GPU crate 620 passed, 38 ignored. Workspace asset-policy test failed on two unchanged upstream oversized Rust source files (`host.rs`, `lower.rs`); do not weaken the policy. |
| 2026-12-02 | Owner revised goal to local console-like gameplay; no streaming | Updated objectives and acceptance criteria. Documentation only; no new engine behavior. |

| 2026-12-02 | Engine experiment 03 `7fe34260`, `shadow.rs` `wide_each` / `wide_chunks`, `VICTORY_WIDE_INLINE_SMALL=1`; workflow `84d0f713`; A/B instructions `816ec647` | Source and tests committed. Windows validation pending. No performance measured. First successful artifact remains the control. |

| 2026-12-02 | [Windows validation run 46865646875](https://github.com/ghostflamestudio-source/foxhound/actions/runs/46865646875), revision `53830f6d` | Success: Python 9/9, worker tests 6/6 in all four configurations (one ignored each), both builds and artifact 15595698189. Standard CI still fails unchanged upstream file-size policy. |
| 2026-12-02 | Experiment 04 `8160ee95`, `resource.rs` `let_go_idle` pending retirement storage reuse, `VICTORY_RETIRED_REUSE=1`; workflow `99a76a5a`; docs `c850e005` | Source and regression test committed; Windows validation pending. Retains pending capacity; no eligibility or synchronization change. No speedup measured. |

| 2026-12-02 | Standalone local recorder `f63fb415`, frame summary `8acada5c`, smoke test/artifact workflow `c67605cb` | Captures process CPU/RAM, logical CPU counters, optional GPU counters and existing local engine log. Windows smoke test pending; GPU path and overhead not tested on target. No engine changes. |

| 2026-12-02 | [Windows validation run 46869304001](https://github.com/ghostflamestudio-source/foxhound/actions/runs/46869304001), revision a71f24e9 | Passed texture retirement tests, recorder smoke test, both builds; package 15598219277 and recorder 15597923286. Standard CI failed only the existing source-file size policy. No target FPS measured. |
| 2026-12-02 | Synthetic scheduler benchmark workflow a9f35c7a | Three alternating A/B repetitions of existing ignored pass_overhead test, four workers, inline-small off; uploads timings and runner metadata. Runs on hosted Windows CPU, not target hardware. Timing results pending. Does not isolate inline-small or retirement reuse. |
| 2026-12-02 | Source split 192f9ad1 | Extracted 13 host test modules and lower tests plus packing helpers. UTF-8 sizes host.rs 642401 and lower.rs 653994, both below 655360; policy unchanged. Compilation and full policy test pending. lower.rs has little headroom. No engine performance gains claimed. |

| 2026-12-02 | Build 04, revision 893fa1dc | Standard CI 46878940769 and Windows validation 46878940793 both passed; package 15603431506, recorder 15600903282, synthetic timings 15602112435. Median mean sleeping overhead original 46.0 us vs batch count 46.1 us; hot original 23.8 us vs batch count 23.0 us. No meaningful queue-count gain or target FPS measured. |
| 2026-12-02 | Architectural audit 1353ac28 | See [ARCHITECTURE-AUDIT.md](tools/cpu-headroom/ARCHITECTURE-AUDIT.md). Ranked scheduler, journal, refresh, workers and cache. Static inspection only; no engine changes. |

**Current task:** Collect repeatable authorized target-PC baseline with experimental switches disabled and separate cold/warm cache states; run existing diagnostics and rank critical-path costs. Synthetic worker contention benchmark is the next independent CI experiment. Keep Build 03 and Build 04 as controls; no backend rewrite or cache bypass without evidence.

| 2026-12-03 | Build 05 GPU preparation research branch | Standalone synthetic D3D12 8x8 tile conversion benchmark (05b27b35, state correction 0e94e72d), documentation 805055ed, existing CI matrix plus all-three-on GPU crate tests af5813a1, WARP validation workflow 4f1ee905. No engine modifications. All Windows checks pending; no hardware timing or FPS measured. |

**Build 05 next task:** Check Windows CI, then run the downloadable synthetic benchmark on the intended hardware adapter and compare end-to-end CPU/GPU timings and correctness. Do not integrate detiling into the engine or allocate permanent GPU memory until hardware evidence and existing engine profiling justify it. The prototype uses a generic synthetic layout and is not a console texture decoder. Preserve Build 04 controls and do not merge without owner approval.

| 2026-12-03 | Build 06 separate integration branch | Added gpu_prepare.rs 331056e3; hooked into Staging::detile 6df5428f; CI 5f7278f6; follow-up 37140b2e. Opt-in GPU conversion with synchronous readback and original CPU fallback, 16 MiB device buffer cap; no title content. Compile/tests pending. No measured performance. Build 05 preserved. |

**Build 06 next task:** Verify integration CI and WARP parity; only after success test authorized workloads with GPU_PREPARE=0 vs 1, confirm logs record actual eligible GPU work and compare frame times. See [integration protocol](tools/gpu-preparation/INTEGRATED.md). No GPU-resident staging redesign yet.

## 7. Required end-of-session update

Before handing off, update the checklist and append a dated entry including:
- What was changed, exact file/symbol names, commit SHA or pending diff.
- Commands actually run and results (pass/fail/not run; include reason).
- Actual measurements and comparison baseline, or explicitly "not measured".
- Open problems, correctness risks, rejected approaches and why.
- Exactly one recommended next task and any prerequisites/blockers.

For a new AI session: read this file, then the experiment README and latest branch diff. Confirm current state from Git rather than assuming this file is up to date. Resume the first actionable unchecked item, update the record as work proceeds, and preserve all existing progress.
