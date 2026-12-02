# Baseline build and experiment preparation

Verified against starting revision 4114bdccdae9b98bcd95d991dd0c193a959fd694 (2026-12-02). Windows validation run 46860714277 subsequently compiled both diagnostic and distribution packages at revision b0c4a1c0f7ed11ab6631fbafeae384925170a808. The target PC has not yet been benchmarked.

## Prerequisites

Windows x64, Git, Rustup, Visual Studio 2022 Build Tools with VCTools and recommended Windows SDK components. Upstream README specifies about 10 GB disk for the build. The repository pins Rust 1.98.1 and x86_64-pc-windows-msvc in rust-toolchain.toml; Cargo.toml also declares a workspace minimum of 1.88, which does not replace the pinned toolchain. Verify availability on the Windows machine; do not silently change the pin.

In a fresh PowerShell window after prerequisites are installed:

    git clone --branch performance/cpu-headroom https://github.com/ghostflamestudio-source/foxhound.git
    cd foxhound
    git status --short
    git rev-parse HEAD
    rustc -Vv
    cargo -V
    cargo build --release --locked -p victory
    cargo build --locked --profile diag -p victory --features diagnostics

Upstream's scripts/build-launcher.ps1 -Package builds the C# launcher and distribution-profile engine using fat LTO, one codegen unit and x86-64-v3. Keep release/diagnostic/distribution results separate; do not compare different optimization profiles as though they were the same.

The diagnostics feature is forwarded from apps/victory to victory-hle and from there to victory-gpu. The source's GAPS report is conditional on the diagnostics feature and the refresh-front path; a missing report is not evidence of zero gaps. Capture sanitized diagnostics only from an authorized workload. Do not include title binaries, dumps or third-party assets in the public repository.

## Offline reference model

    cd tools/cpu-headroom
    python -m unittest -v

range_model.py is a Python reference implementation for planning bounded half-open intervals within a dependency-safe group. It merges overlaps and small gaps, then joins the cheapest remaining gaps to meet a piece budget. It does not touch memory or handle GPU synchronization, write epochs or aliasing. It is not wired into the engine, and the budget and gap size are experimental parameters, not recommendations.

Unit tests cover empty/zero ranges, overlap, adjacency, sparse ranges, bounded pieces, invalid/overflow endpoints, deterministic permutation and randomized coverage checks (1,000 cases). Correctness tests across actual dependency and alias boundaries are still needed before any integration. No measured runtime savings are claimed.

## Baseline record

Record a new row for each run, including failed runs. Keep logs locally and publish only sanitized statistics.

| Revision | Build profile | Driver | Workload | Switches | Rendered FPS | Median/p95/p99 ms | CPU ms/frame | GPU ms/frame | Peak RAM/VRAM | Texture/frame pacing defects | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Pending | | | | | | | | | | | |

First run the experimental build with its switch disabled, warmed caches, fixed authorized workload and 30 FPS cap. Use 1080p output and Series S-like visual quality as the initial target; no streaming or capture requirement. Record render resolution and upscaler separately. Compare identical visual settings; do not count generated frames. Then collect a diagnostic run separately. See README.md in this folder for the experiment matrix. If the evidence does not support sparse ranges, stop pursuing them and profile the next measured cost.

## Verified first Windows artifact

- [Successful validation run 46860714277](https://github.com/ghostflamestudio-source/foxhound/actions/runs/46860714277)
- [Windows artifact 15594941120](https://github.com/ghostflamestudio-source/foxhound/actions/runs/46860714277/artifacts/15594941120), expires 2026-12-09; revision b0c4a1c0.
- Distribution ZIP SHA-256 from build log: 6F30F5DD56C3D5331A02F6F2BE13577F68900482DAC145D5A2F839EB522B0BF7.
- 9 Python tests and 5 worker tests in each switch state passed; one worker benchmark ignored in each state. Standard CI passed both Clippy checks and 620 GPU tests but failed the upstream source-file size policy. No runtime performance measurements yet.

## Experiment 02 — worker queue accounting

Commit c2c914b7 changes only the worker queue's count publication. The default is the original per-job path; VICTORY_WIDE_BATCH_COUNT=1 opts into a single atomic add per batch. The job queue, completion condition variable and wake policy are unchanged. This removes enqueue-side atomic operations, not all worker synchronization.

The fork's draft PR #1 is the CI validation vehicle; do not merge it. If Actions is enabled, the CPU headroom Windows validation workflow tests both switch states in separate processes, compiles diagnostics and builds a source-only-engine test package (no third-party game data). Download a package only from a successful run on the expected branch/commit.

For local synthetic validation, run from repository root in PowerShell:

    $env:VICTORY_WIDE_BATCH_COUNT = '0'
    cargo test --locked --release -p victory-gpu wide_tests -- --test-threads=1
    $env:VICTORY_WIDE_BATCH_COUNT = '1'
    cargo test --locked --release -p victory-gpu wide_tests -- --test-threads=1
    Remove-Item Env:VICTORY_WIDE_BATCH_COUNT

The upstream ignored pass_overhead benchmark can be run in separate processes with each setting using cargo test --locked --release -p victory-gpu pass_overhead -- --ignored --nocapture --test-threads=1. Repeat and compare; it is a synthetic scheduler benchmark, not an FPS prediction. Rollback: unset VICTORY_WIDE_BATCH_COUNT or set it to 0. Do not combine with other changes until isolated results are recorded.

## Experiment 03 — inline empty and single work batches

Commit 7fe34260 changes wide_each and wide_chunks in shadow.rs. VICTORY_WIDE_INLINE_SMALL=1 bypasses counter/work Arc and job wrapper construction for zero or one piece (wide_chunks already returned for zero). No new parallelism, memory access, GPU synchronization or rendering behavior is intended. The original wide() path already executed a single job on the submitting thread, including propagation of panic. Multi-piece batches still use the original worker pool. The switch is off by default.

Validation workflow commit 84d0f713 adds separate inline-only and combined test processes. The indexed_work_covers_every_item test checks exact per-index coverage for zero, one, multiple and mixed first/second batches, including normalized zero chunk size and partial final chunks.

For synthetic tests, keep the first queue experiment disabled and compare separate processes:

    $env:VICTORY_WIDE_BATCH_COUNT = '0'
    $env:VICTORY_WIDE_INLINE_SMALL = '0'
    cargo test --locked --release -p victory-gpu wide_tests -- --test-threads=1
    $env:VICTORY_WIDE_INLINE_SMALL = '1'
    cargo test --locked --release -p victory-gpu wide_tests -- --test-threads=1

Unset both variables after the tests. In any subsequent authorized workload benchmark, test baseline, batch-count only, inline-small only and both only after the individual cases pass. Keep the earlier successful artifact as the control. The benefit is hypothetical; frequency of small batches and allocation savings must be measured. Do not infer FPS gains from source inspection.

Status at commit: source change and test committed; compilation, new tests and performance results pending.

## Verified second Windows artifact

- [Successful validation run 46865646875](https://github.com/ghostflamestudio-source/foxhound/actions/runs/46865646875), revision 53830f6d.
- [Artifact 15595698189](https://github.com/ghostflamestudio-source/foxhound/actions/runs/46865646875/artifacts/15595698189), expires 2026-12-09.
- Distribution ZIP SHA-256: 9E21138B4DF9A588749C007FDFEEAE7CE1F3ADEFFAEE9F7E4B5094D19D7DEA8B.
- Python 9/9; worker tests 6/6 in each of four switch configurations (one ignored per configuration); diagnostic and distribution builds passed.
- Standard CI still fails the upstream file-size policy; no measured performance improvement.

## Experiment 04 — retain pending texture retirement storage

Commit 8160ee95 changes the REPLACED queue processing in resource.rs let_go_idle. VICTORY_RETIRED_REUSE=1 uses Vec::extract_if to retain the allocation for pending resources and move only eligible entries into a separate collection. The same time/frame eligibility predicate is called once per entry. Both orderings and lock release before retiring are preserved. Default behavior is unchanged. Retained capacity may consume more small amounts of CPU memory after large bursts; measure before enabling permanently. This does not alter VRAM eviction eligibility, texture streaming quality or synchronization.

Regression test retired_reuse_preserves_order_and_capacity checks mixed, none-ready, all-ready and empty cases. Workflow 99a76a5a adds it as a package build gate. Compile and test results pending. Compare separately with the other experimental switches disabled. Rollback: unset VICTORY_RETIRED_REUSE or set to 0. No measured gains.

720p output is an acceptable initial authorized-workload milestone, with 30 rendered FPS target and occasional 25 FPS dips (40 ms) tolerated as an interim result, not a final acceptance guarantee. Record 1% lows/p99 frame times and visible stutter; preserve graphical correctness. Progress to 1080p after stability is demonstrated.
