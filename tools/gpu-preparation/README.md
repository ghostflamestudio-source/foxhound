# Build 05 research: standalone GPU preparation benchmark

This is a source-only synthetic D3D12 buffer detiling experiment, not a change to the engine. It accepts no title input and uses only a generated 8x8-tiled 32-bit layout; it does not implement the console's proprietary layout or texture codec. Do not infer gameplay performance or rendering correctness from this benchmark.

## Run on Windows

Download and extract the successful `foxhound-gpu-preparation-benchmark` Actions artifact. From PowerShell:

    .\detile-bench.exe | Tee-Object -FilePath hardware-results.txt

Close other GPU-heavy apps first. The program selects the first hardware D3D12 adapter and prints its name. Check that it is the intended GPU. It runs two small cases and 64/128/256 MiB device-local input+output buffer cases, with one warm-up and three alternating A/B repetitions. For a quick smoke run add `--smoke`. For debug layer validation add `--debug` if Windows Graphics Tools is installed. `--warp` explicitly selects Microsoft's software rasterizer, for correctness only; its timings are not hardware results.

Each route leaves linearized data in a device buffer: the CPU route writes linear output to an upload buffer, then copies it; GPU route uploads tiled input and dispatches a compute shader. Timed end-to-end includes staging writes, submission, copy, compute if used, and completion wait. CPU preparation is separately reported. Verification readback and input generation are outside both timing windows. Every output word is checked against a seeded expected value; inputs change per repetition. Each case reuses its allocated buffers until all fence-completed repetitions are verified. This is serialized, not an asynchronous throughput benchmark. The CPU reference is scalar, not the engine's optimized implementation.

The standalone program snapshots the DXGI local memory budget before each hardware case, allows up to 256 MiB total device input/output and leaves a proposed 512 MiB margin. It skips cases that do not fit (exit 2 for partial completion; 3 if none run), fails on mismatches/failed API calls (exit 1), and returns 0 if all requested cases pass. Upload/readback and CPU memory are additional, and the check does not guarantee future residency. No permanent VRAM reservation, live engine allocation, game integration, or 4 GiB reservation. WARP bypasses the VRAM guard; compile-time tests cover the guard arithmetic.

CI builds with MSVC, runs all five WARP cases, checks sample count and uploads the executable and results. Normal engine CI additionally tests the previous experimental switches both separately and combined; the new combined GPU crate test covers the three existing engine experiments. They remain off by default in engine packages for reproducible comparisons.

## Decision gate

Compare hardware end-to-end medians and CPU preparation time, record adapter and memory budget, retain correctness checks. If hardware results are encouraging, first profile the existing engine's texture/copy timings using authorized or synthetic workloads; an integration prototype would require an independently tested format implementation, dependency/fence ownership, bounded allocation, and safe fallbacks. No speedup or engine change claimed.
