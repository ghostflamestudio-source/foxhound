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
