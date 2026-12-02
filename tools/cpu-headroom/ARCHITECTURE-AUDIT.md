# Architectural audit — CPU critical path and cache lifetime

Audit revision: 893fa1dcf42ceaab9297865f631ef08f75aea334 (2026-12-02).
Scope: open-source compatibility layer, synthetic or authorized workloads only.
This is static inspection, not a measured target-machine profile. It does not establish that the architecture is irreparable.

## Findings, source evidence, and proposed direction

| Priority | Source and symbols | Observed design | Candidate action and gate |
| --- | --- | --- | --- |
| P0 | queue/behind.rs, Lane::serve/look/step (lines 265–437) | Single consumer; step constructs queue heads, scans pending items and takes the state mutex multiple times. FIFO within each queue, cross-queue readiness, presents and folded parts are deliberate constraints. Work::go executes outside the queue-state mutex. | Measure selection overhead separately from actual preparation and submission. If material, model per-queue heads and ready selection in a pure synthetic scheduler before any integration. Do not parallelize ordered execution blindly. |
| P0 | host.rs, late_line, split_line, journal_short, Batch::refresh_front (lines 4936, 10003, 10087, 10553); watch.rs, JOURNAL/read_journal/nothing_new_in | Global journal RwLock; checks can hold a read guard across multiple copies. Source comment reports simultaneous 2.5–4.8 ms helper waits on 2026-12-01. Existing short-lock switch changes guard scope. | Compare original and short-lock path with identical synthetic or authorized workloads; distinguish wall-clock waits from summed worker time. Consider per-range ownership only after alias and write-epoch tests. Never remove the guard to reduce timings. |
| P1 | host.rs, Batch::refresh_front/front_spans/written_spans/flush_one | Covering spans merge memory ranges, record writes and track ahead-of-refresh state. Existing GAPS diagnostics compare covering range with ranges joined within 64 KiB; they do not prove actual copied bytes or cost. | Capture GAPS plus actual copy and refresh costs first. Only if material, extend offline interval model with dependency/alias/write interleaving tests. |
| P1 | shadow.rs, wide_threads/wide/passes_hot_us | Shared worker queue, per-batch completion lock; default workers 3/8 logical CPU count (four on twelve). Existing hot-helper option can oversubscribe CPU under contention. Source comments cite reversal from 28 to 119 us with 40 busy threads on 32 logical CPUs. | Run controlled synthetic load matrix with 2/4/6 helpers and idle/contended CPU, compare sleeping and awake cases. Record logical CPU count and load; do not tune global defaults from idle hosted runner. |
| P1 | build.rs, files/main; shader_cache.rs, translator_stamp/build; pipeline/known.rs, fingerprint; victory-pipeline/src/cache.rs, CacheKey | BLAKE3 keys on shader inputs plus translator identity/settings; translator hashes all files recursively in victory-shader/src including tests, names and normalized content. Known pipeline fingerprint also includes driver, executable path and sampler ordering. | Refactor moved shader source files, so translator identity changed; expect a new cache namespace, not proof of full retranslation. Keep cache validation conservative. Measure cold/warm misses separately from pipeline creation and validate output. Investigate test-only invalidation with a dedicated change and dependency tests, not manual reuse of incompatible entries. |
| P2 | pipeline.rs, shader | Full input hash before shared SHADERS map mutex; allocation and ambient role inspection on new entry. | Measure hash time, hit rate and lock wait before considering sharding or moving independent work. |

## Correctness boundaries

- Keep queue order, fence visibility, dependency checks, resource lifetimes, alias/write epochs and GPU/CPU ownership semantics intact.
- Existing async submit, relay and split send mechanisms already aim to overlap work. Audit their actual settings and diagnostics before adding another scheduling layer.
- Parallelize immutable preparation only if it is independent of mutable memory and submission order. Commit side effects in their required order.
- Cache input keys identify required conversions; they do not by themselves verify the integrity of arbitrary well-formed output bytes. Never bypass validation, copy stale entries across translator versions or use title-specific patches.
- No proprietary content, raw private logs or game binaries in this public repository.

## Verified Build 04

Revision 893fa1dc. Standard CI 46878940769 and Windows validation 46878940793 both completed successfully, including the asset-policy test, all targeted tests and package.
Artifacts: Windows package 15603431506; recorder 15600903282; synthetic scheduler 15602112435.
Source split preserved the 655360-byte limit; lower.rs remains close to it. Keep prior Build 03 as a control and compare warm caches independently.

Synthetic pass_overhead, four helpers, five 20-us pieces, no competing synthetic threads, three alternating repetitions. Median of each run's mean overhead (microseconds):
- Original sleeping: 46.0 (47.9, 46.0, 43.1).
- Batch-count sleeping: 46.1 (49.0, 46.1, 44.4).
- Original hot: 23.8 (23.6, 23.8, 24.2).
- Batch-count hot: 23.0 (23.0, 22.9, 25.0).
Hot helpers reduce idle synthetic overhead, but batch-count alone did not demonstrate a meaningful benefit. No gameplay FPS or small-batch/retirement speedup measured. Do not enable by default.

## Next action and decision gates

1. Establish a repeatable authorized target-PC baseline and collect existing diagnostic timing categories: CPU preparation wall time, queue delay, GPU idle/busy, memory refresh and journal waits, actual bytes, cache hits/misses and pipeline creation, frame-time windows. Record settings and warm/cold status. Keep profiler overhead separate.
2. In parallel, run synthetic scheduler contention matrix; compare identical conditions and report noise, not extrapolated FPS.
3. Rank bottlenecks by critical-path milliseconds, not aggregate worker time. At 30 rendered FPS the frame budget is 33.33 ms; do not add overlapping durations as if serial.
4. Choose a single measured target; build a pure model and correctness tests first. Only then consider an opt-in production change.
5. Revisit architecture after data. A full replacement is not justified by static inspection.

No engine edits in this audit. No runtime tests performed by this audit itself; previous CI results verified from completed job logs.
