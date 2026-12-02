"""Analyze Foxhound's existing GAPS diagnostics; no game or engine changes."""
import argparse
import csv
import re
from pathlib import Path
from statistics import median

PATTERN = re.compile(
    r"refreshes in front of a submission's steps, per frame: "
    r"(?P<copies>\d+) copies over spans of (?P<span>\d+(?:\.\d+)?) MB in all; "
    r"joined only within 64 KiB their ranges are (?P<joined>\d+(?:\.\d+)?) MB "
    r"in (?P<pieces>\d+) pieces"
)

def samples(text):
    for match in PATTERN.finditer(text):
        copies, span, joined, pieces = (float(match[k]) for k in ('copies','span','joined','pieces'))
        yield {'copies': int(copies), 'span_mib': span, 'joined_mib': joined,
               'pieces': int(pieces), 'gap_mib': round(max(0., span-joined), 3),
               'gap_pct': round(100*max(0., span-joined)/span, 3) if span else 0.,
               'extra_pieces': int(pieces-copies)}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('logs', type=Path, nargs='+')
    parser.add_argument('--csv', type=Path, help='Optional per-report CSV output')
    args = parser.parse_args()
    all_rows=[]
    for path in args.logs:
        data=path.read_bytes()
        encoding='utf-16' if data.startswith((b'\xff\xfe',b'\xfe\xff')) else 'utf-8-sig'
        rows=list(samples(data.decode(encoding, errors='replace')))
        if not rows:
            print(f'{path}: no matching GAPS reports; check diagnostics build and refresh-front path.')
            continue
        for i,row in enumerate(rows,1):
            all_rows.append({'log':str(path), 'report':i, **row})
        print(f'{path}: {len(rows)} reports (unweighted medians of per-frame report averages)')
        for field in ('span_mib','joined_mib','gap_mib','gap_pct','extra_pieces'):
            print(f'  {field}: {median(r[field] for r in rows):.2f}')
    if args.csv and all_rows:
        with args.csv.open('w',newline='',encoding='utf-8') as f:
            writer=csv.DictWriter(f,fieldnames=list(all_rows[0]))
            writer.writeheader(); writer.writerows(all_rows)
    print('Address coverage only: gaps are not necessarily copied bytes, CPU time saved, or FPS gains.')
    return 0 if all_rows else 1

if __name__=='__main__':
    raise SystemExit(main())
