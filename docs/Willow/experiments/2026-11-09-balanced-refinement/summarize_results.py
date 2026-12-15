"""Validate and summarize the balanced-refinement paired measurements."""

import csv
import json
from pathlib import Path
import statistics

output = Path(__file__).resolve().parent
records = [json.loads(line) for line in (output / 'balance2-final-paired.jsonl').read_text().splitlines()]
metrics = ['setup_ms', 'generation_ms', 'encoding_ms', 'verification_ms', 'queue_p95_ms',
           'total_ms', 'peak_rss_kib', 'setup_bytes', 'client_bytes', 'proof_bytes',
           'verifier_bytes', 'request_bytes', 'response_bytes']
scenarios = [(2, 1000, 0), (16, 1000, 0), (16, 1000, 1), (16, 1000, 4),
             (16, 1000, 15), (64, 1000, 0), (64, 1000, 1), (64, 1000, 32),
             (64, 1000, 63), (8, 100000, 0), (2, 1000, 1), (4, 1000, 3), (8, 1000, 7)]
scenarios = [(n, length, invalid, 'prefix') for n, length, invalid in scenarios]
scenarios.extend([(64, 1000, 1, 'suffix'), (64, 1000, 32, 'spread'),
                  (64, 1000, 63, 'suffix'), (16, 100000, 1, 'spread'),
                  (65, 1000, 1, 'suffix')])
assert len(records) == len(scenarios) * 2 * 6
groups = {}
identities = {}
for record in records:
    assert record['exit_code'] == 0
    value = json.loads(record['stdout'].splitlines()[0])
    value['peak_rss_kib'] = int(record['stderr'].strip().removeprefix('peak_rss_kib='))
    command = record['command']
    pattern = command[command.index('--invalid-pattern') + 1] if '--invalid-pattern' in command else 'prefix'
    variant = record['variant']
    assert variant in ('dense', 'optimized')
    assert value['proof_format'] == 'linear_dense'
    assert value['accepted'] == value['actual_clients'] - value['invalid_clients']
    assert value['batch_size'] == value['actual_clients'] and value['max_clients'] == 1000
    assert record['binary_sha256'] == identities.setdefault(variant, record['binary_sha256'])
    scenario = (value['actual_clients'], value['length'], value['invalid_clients'], pattern)
    assert scenario in scenarios
    repetitions = groups.setdefault((*scenario, variant), {})
    assert record['repetition'] not in repetitions
    repetitions[record['repetition']] = value

rows = []
for key, repetitions in groups.items():
    assert set(repetitions) == set(range(6))
    row = dict(zip(['clients', 'length', 'invalid', 'pattern', 'variant'], key))
    for metric in metrics:
        samples = [value[metric] for value in repetitions.values()]
        row[metric] = statistics.median(samples)
        row[metric + '_min'] = min(samples)
        row[metric + '_max'] = max(samples)
    rows.append(row)
assert len(rows) == len(scenarios) * 2
with (output / 'summary.csv').open('w', newline='', encoding='utf-8') as handle:
    writer = csv.DictWriter(handle, fieldnames=rows[0].keys())
    writer.writeheader()
    writer.writerows(rows)

comparisons = []
for scenario in scenarios:
    values = [next(row for row in rows if tuple(row[name] for name in
              ['clients', 'length', 'invalid', 'pattern', 'variant']) == (*scenario, variant))
              for variant in ('dense', 'optimized')]
    baseline, candidate = values
    comparison = dict(zip(['clients', 'length', 'invalid', 'pattern'], scenario))
    for metric in metrics:
        comparison[metric + '_change_pct'] = 100 * (candidate[metric] / baseline[metric] - 1)
        if metric.endswith('_bytes'):
            for repetition in range(6):
                assert groups[(*scenario, 'dense')][repetition][metric] == groups[(*scenario, 'optimized')][repetition][metric]
    for metric in ['generation_ms', 'verification_ms', 'encoding_ms', 'total_ms', 'peak_rss_kib']:
        paired = [100 * (groups[(*scenario, 'optimized')][i][metric] /
                        groups[(*scenario, 'dense')][i][metric] - 1) for i in range(6)]
        comparison['paired_' + metric + '_change_pct'] = paired
    comparison['rss_change_kib'] = candidate['peak_rss_kib'] - baseline['peak_rss_kib']
    comparisons.append(comparison)
    print('| ' + ' | '.join(str(value) for value in scenario) + ' | ' +
          ' | '.join(f'{comparison[metric + "_change_pct"]:+.2f}%' for metric in
                     ['generation_ms', 'encoding_ms', 'verification_ms', 'total_ms', 'peak_rss_kib']) + ' |')
(output / 'comparisons.json').write_text(json.dumps({'binary_sha256': identities,
    'records': len(records), 'scenarios': comparisons}, indent=2) + '\n', encoding='utf-8')
print(json.dumps({metric: [min(row[metric] for row in comparisons), max(row[metric] for row in comparisons)]
                 for metric in comparisons[0] if isinstance(comparisons[0][metric], (int, float))
                 and (metric.endswith('_change_pct') or metric == 'rss_change_kib')}, indent=2))
