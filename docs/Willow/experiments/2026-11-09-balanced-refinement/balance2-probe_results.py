import hashlib
import json
from pathlib import Path
import statistics
import subprocess
import sys
import time

stage, baseline, candidate = sys.argv[1:4]
repetitions = int(sys.argv[4]) if len(sys.argv) > 4 else 3
root = Path('/mnt/willow-build')
binaries = {name: root / 'bin' / binary for name, binary in [('baseline', baseline), ('candidate', candidate)]}
hashes = {name: hashlib.sha256(path.read_bytes()).hexdigest() for name, path in binaries.items()}
scenarios = [(16, 1000, 0), (16, 1000, 15), (64, 1000, 0), (64, 1000, 1), (64, 1000, 63), (8, 100000, 0)]
if len(sys.argv) > 5 and sys.argv[5] == 'small':
    scenarios = [scenarios[0], scenarios[-1]]
if len(sys.argv) > 5 and sys.argv[5] == 'encoding':
    scenarios = [(64, 1000, 1)]
records = []
with (root / 'logs' / (stage + '-paired.jsonl')).open('x') as output:
    for clients, length, invalid in scenarios:
        for repetition in range(repetitions):
            variants = list(binaries)
            if repetition % 2:
                variants.reverse()
            for variant in variants:
                command = ['/usr/bin/time', '-f', 'peak_rss_kib=%M', str(binaries[variant]),
                           '--handler', 'experiment', '--actual-clients', str(clients),
                           '--input-length', str(length), '--invalid-clients', str(invalid),
                           '--batch-size', str(clients), '--max-num-clients', '1000']
                if len(sys.argv) > 5 and sys.argv[5] == 'encoding':
                    command.extend(['--invalid-pattern', 'suffix'])
                result = subprocess.run(command, capture_output=True, text=True)
                record = {'variant': variant, 'repetition': repetition, 'command': command,
                          'binary_sha256': hashes[variant], 'timestamp_utc': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()),
                          'exit_code': result.returncode, 'stdout': result.stdout, 'stderr': result.stderr}
                output.write(json.dumps(record) + '\n')
                output.flush()
                result.check_returncode()
                metrics = json.loads(result.stdout.splitlines()[0])
                metrics['peak_rss_kib'] = int(result.stderr.split('peak_rss_kib=')[1].splitlines()[0])
                assert metrics['accepted'] == clients - invalid
                records.append((variant, (clients, length, invalid), metrics))
        comparison = {'scenario': [clients, length, invalid]}
        for key in ['generation_ms', 'encoding_ms', 'verification_ms', 'total_ms', 'peak_rss_kib']:
            medians = [statistics.median(m[key] for v, s, m in records if v == variant and s == (clients, length, invalid)) for variant in binaries]
            comparison[key] = medians + [100 * (medians[1] / medians[0] - 1)]
        print(json.dumps(comparison), flush=True)
