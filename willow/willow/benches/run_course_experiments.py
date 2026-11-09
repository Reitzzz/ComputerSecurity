"""Interleave baseline and candidate complete-aggregation measurements."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--baseline', type=Path, required=True)
    parser.add_argument('--candidate', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--repetitions', type=int, default=3)
    parser.add_argument('--comparison', choices=('upstream', 'wire'), default='upstream')
    args = parser.parse_args()
    if args.repetitions < 1:
        parser.error('--repetitions must be positive')
    names = ('balanced', 'dense') if args.comparison == 'wire' else ('upstream', 'balanced')
    binaries = dict(zip(names, (args.baseline.resolve(strict=True), args.candidate.resolve(strict=True))))
    hashes = {name: hashlib.sha256(path.read_bytes()).hexdigest() for name, path in binaries.items()}
    scenarios = [(2, 1000, 0), (16, 1000, 0), (16, 1000, 1), (16, 1000, 4),
                 (16, 1000, 15), (64, 1000, 0), (64, 1000, 1),
                 (64, 1000, 32), (64, 1000, 63), (8, 100000, 0),
                 (2, 1000, 1), (4, 1000, 3), (8, 1000, 7)]
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with args.output.open('x', encoding='utf-8') as output:
        for clients, length, invalid in scenarios:
            variants = ([('balanced', clients), ('dense', clients)] if args.comparison == 'wire'
                        else [('upstream', 1), ('balanced', 1), ('balanced', clients)])
            for repetition in range(args.repetitions):
                # Rotate order so each variant appears in each position once.
                order = repetition % len(variants)
                for variant, batch in variants[order:] + variants[:order]:
                    command = ['/usr/bin/time', '-f', 'peak_rss_kib=%M', str(binaries[variant]),
                               '--handler', 'experiment', '--actual-clients', str(clients),
                               '--input-length', str(length), '--invalid-clients', str(invalid),
                               '--batch-size', str(batch), '--max-num-clients', '1000']
                    result = subprocess.run(command, capture_output=True, text=True)
                    record = {'variant': variant, 'repetition': repetition, 'command': command,
                              'binary_sha256': hashes[variant],
                              'timestamp_utc': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()),
                              'exit_code': result.returncode, 'stdout': result.stdout, 'stderr': result.stderr}
                    output.write(json.dumps(record) + '\n')
                    output.flush()
                    result.check_returncode()
                    metrics = json.loads(result.stdout.splitlines()[0])
                    assert metrics['proof_format'] in ('linear', 'linear_dense'), metrics
                    if args.comparison == 'wire':
                        assert metrics['proof_format'] == ('linear_dense' if variant == 'dense' else 'linear'), metrics
                    assert metrics['accepted'] == clients - invalid, metrics
                    print(json.dumps({'variant': variant, 'repetition': repetition, **metrics}), flush=True)


if __name__ == '__main__':
    main()
