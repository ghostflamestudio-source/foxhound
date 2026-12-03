# Build 06: integrated GPU preparation experiment

Build 05 remains the separate standalone benchmark. Build 06 actually calls the new GPU detiling path from the engine's ordinary texture staging preparation. It is off by default. For a separate all-on experimental run, enter the following in Further switches, restart the program, and confirm the engine log shows the GPU preparation experiment enabled:

    WIDE_BATCH_COUNT=1
    WIDE_INLINE_SMALL=1
    RETIRED_REUSE=1
    GPU_PREPARE=1

For attribution, also compare the same build with all four disabled and with GPU_PREPARE alone. Keep test settings and cache warmth constant and use only synthetic or authorized workloads. No title profiles or content are included.

The engine path is restricted to single-mip, single-slice, uncompressed 32-bit, non-XOR tiled 2D layouts with at least 256 KiB input and a complete source snapshot; no on-demand levels. It derives bounded X/Y offsets from the existing generic layout implementation. A reusable independent compute queue has two 8 MiB device-local buffers, plus separate host upload/readback buffers. The pool is not allocated unless current DXGI budget headroom exceeds 512 MiB plus the device buffer size, and is released under pressure when next checked. No 4 GiB reservation. A busy pool, unsupported layout, missing budget, initialization error or compute error falls back to the original CPU detile; any uncertain in-flight submission is retained until process exit rather than reused or freed. A GPU timeout disables the path for the process. Hardware failures can still affect the shared device.

This is a synchronous **readback integration**, not the proposed final GPU-resident pipeline: GPU output is read back into the original CPU staging rows, then uploaded by the existing engine. This preserves existing submission/resource lifetime behavior but adds transfer and wait cost; it may be slower and is intentionally narrow. No claims of improved FPS or visual correctness on real hardware. If logs show few eligible calls or worsening timing, leave the switch off. Log entries show first success and each 100 successes, total output bytes and total wall time. Engine frame timing logs remain necessary to judge benefit.

Tests validate axis mapping against the existing Layout::offset and WARP output against the actual CPU Layout::detile with padding and repeated changing inputs. CI must pass before distributing a package. Next research gate: measured end-to-end results and profiling; a GPU-resident output path needs explicit submission lifetimes and ordered resource barriers before replacing existing staging.
