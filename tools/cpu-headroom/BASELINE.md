# Baseline build and experiment preparation

Verified against starting revision 4114bdccdae9b98bcd95d991dd0c193a959fd694 (2026-12-02). These are inspected build instructions, not a successful Windows build.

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

| Revision | Build profile | Driver | Workload | Switches | Rendered FPS | Median/p95/p99 ms | CPU ms/frame | GPU ms/frame | Peak RAM/VRAM | Capture drops | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Pending | | | | | | | | | | | |

First run unchanged engine, warmed caches, fixed workload. Then collect a diagnostic run separately. See README.md in this folder for the experiment matrix. If the evidence does not support sparse ranges, stop pursuing them and profile the next measured cost.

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
