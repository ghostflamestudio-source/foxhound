# CPU headroom — experiment 01

Goal: reduce CPU time per rendered frame and preserve headroom for other applications on a six-core, twelve-thread PC. This branch is experimental; no engine speedup has yet been established.

## Source findings

- `crates/victory-gpu/src/host.rs`: Batch::add, copy_spans_steps, front_spans, written_spans and flush_one assume a covering interval per copy. Changing only Batch::add would risk breaking ahead-of-write tracking and same-copy update serialization.
- refresh_front already records GAPS diagnostics for ranges joined within 64 KiB.
- `crates/victory-gpu/src/shadow.rs`: the helper pool defaults to four workers on twelve logical processors; spinning and prewarming can contend with application threads.

## Run experiment

Use an authorized workload and an existing diagnostics log containing the GAPS reports from the refresh-front path. Python 3 only; no external dependencies.

    python tools/cpu-headroom/analyze_refresh.py baseline.log --csv baseline.csv
    cd tools/cpu-headroom
    python -m unittest -v

The reported MB are actually MiB. Results are unweighted medians of report averages, not individual-frame measurements. Gaps measure address coverage, not necessarily transferred bytes or savings. Extra pieces can introduce overhead.

## Benchmark plan

Hold scene, driver, warmed cache, settings, duration and capture settings constant. Disable frame generation when measuring rendered FPS. Repeat with background capture off and on separately.

| Case | Change relative to baseline |
|---|---|
| A | Unmodified defaults |
| B | VICTORY_JOURNAL_SHORT=1 |
| C | VICTORY_WIDE_THREADS=2 |
| D | VICTORY_WIDE_THREADS=3 |
| E | VICTORY_WIDE_THREADS=4 |
| F | VICTORY_WIDE_THREADS=6 |

Keep VICTORY_WIDE_SPIN=0 and VICTORY_PASSES_HOT=0 in all runs. Record rendered FPS, p95/p99 frame time, CPU time per frame, system CPU use, GPU use, commit memory and capture dropped/skipped frames.

If coverage savings are substantial, prototype bounded intervals per copy, serialize same-copy updates, preserve write and alias boundaries, and test dense, sparse, overlapping and write-interleaved cases. Do not alter synchronization until correctness tests and measurements justify it.
