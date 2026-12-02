# CPU headroom — experiment 01

Goal: reduce CPU time per rendered frame to support stable, console-like local gameplay on a six-core, twelve-thread PC. Target 1080p output and 30 rendered FPS with correct textures and consistent pacing. No streaming requirement. This branch is experimental; no engine speedup has yet been established.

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

Hold authorized workload, driver, warmed cache, render settings, duration and FPS cap constant. Test with streaming and background capture off. Disable frame generation. Start from a Series S configuration at 1080p output; keep image quality comparable between A/B runs.

| Case | Change relative to baseline |
|---|---|
| A | Defaults, experimental queue count disabled |
| A2 | VICTORY_WIDE_BATCH_COUNT=1 only |
| B | VICTORY_JOURNAL_SHORT=1 |
| C | VICTORY_WIDE_THREADS=2 |
| D | VICTORY_WIDE_THREADS=3 |
| E | VICTORY_WIDE_THREADS=4 |
| F | VICTORY_WIDE_THREADS=6 |

Keep VICTORY_WIDE_SPIN=0 and VICTORY_PASSES_HOT=0 in all runs. Record rendered FPS, p95/p99 frame time, CPU time per frame, system CPU use, GPU use, commit memory, texture defects, responsiveness, freezes and crashes. Target 33.33 ms frame pacing; report excursions rather than average FPS alone.

If coverage savings are substantial, prototype bounded intervals per copy, serialize same-copy updates, preserve write and alias boundaries, and test dense, sparse, overlapping and write-interleaved cases. Do not alter synchronization until correctness tests and measurements justify it.


## Standalone performance recorder

record-performance.ps1 is a local-only Windows PowerShell sampler for a selected, authorized running process. It does not launch or modify the process, change settings, upload files, or require Python. Use a normal PowerShell window; choose the PID from Task Manager's Details tab. Example (replace 1234 with the actual PID):

    .\record-performance.ps1 -ProcessId 1234 -Seconds 120 -Interval 2 -Label baseline

Optionally add -EngineLog followed by the literal path to the existing text log. The entire log is copied locally, and frame-time reporting covers that entire snapshot, not just the sampling interval. Use a fresh log for each test. Use -SkipGpu to omit GPU counters if unavailable or too costly.

Results are stored under %LOCALAPPDATA%\FoxhoundPerf in a unique folder:
- samples.jsonl: timestamps, process CPU seconds and machine-normalized CPU %, working/private bytes, logical CPU utilization, RAM, available per-process GPU engine counters and per-adapter/process memory.
- manifest.json: duration, actual sample count, missing-counter errors, label and recorder environment switches (not necessarily the monitored process's environment).
- engine.log: optional local snapshot. frame-windows.csv and frame-summary.json summarize recognized frame-time windows, not global percentiles or rendered FPS.

GPU engine percentages are separate engines, not additive; missing counters are not zero. Sampling overhead is reported and may stretch the requested interval. Compare recorder-on and recorder-off if measuring small gains. Never publish raw logs containing private paths, title content or identifiers; inspect and sanitize before sharing. The smoke test exercises a synthetic log and a running PowerShell process on Windows with GPU counters disabled. Actual GPU counter availability and overhead require target-PC validation.
