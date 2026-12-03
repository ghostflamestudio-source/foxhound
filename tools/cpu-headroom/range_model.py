"""Offline reference model for bounded half-open memory interval planning.

Synthetic ranges only. No runtime integration, memory access, or dependency tracking.
"""
from heapq import nsmallest

MAX_ADDRESS = (1 << 64) - 1

def plan(ranges, *, max_gap=0, max_pieces=8):
    """Return sorted covering intervals, joining small gaps then cheapest gaps.

    Call independently for each already dependency-safe group. Never group across
    writes, aliases, or synchronization boundaries merely to reduce piece count.
    Addresses represent half-open endpoints, bounded to unsigned 64-bit values.
    """
    if not isinstance(max_gap, int) or max_gap < 0:
        raise ValueError('max_gap must be a nonnegative integer')
    if not isinstance(max_pieces, int) or max_pieces < 1:
        raise ValueError('max_pieces must be a positive integer')
    valid = []
    for start, end in ranges:
        if not (isinstance(start, int) and isinstance(end, int)
                and 0 <= start <= end <= MAX_ADDRESS):
            raise ValueError('invalid interval')
        if start != end:
            valid.append((start, end))
    merged = []
    for start, end in sorted(valid):
        if merged and start - merged[-1][1] <= max_gap:
            merged[-1] = (merged[-1][0], max(end, merged[-1][1]))
        else:
            merged.append((start, end))
    if len(merged) <= max_pieces:
        return merged
    gaps = ((merged[i+1][0] - merged[i][1], i)
            for i in range(len(merged)-1))
    join = {i for _, i in nsmallest(len(merged)-max_pieces, gaps)}
    out = [merged[0]]
    for i, (start, end) in enumerate(merged[1:]):
        if i in join:
            out[-1] = (out[-1][0], end)
        else:
            out.append((start, end))
    return out
