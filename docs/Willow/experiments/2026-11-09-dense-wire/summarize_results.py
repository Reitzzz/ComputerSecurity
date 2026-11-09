"""Validate the paired wire-format experiment and summarize its measurements."""

import csv
import json
from pathlib import Path
import statistics

output = Path(__file__).resolve().parent
records = [json.loads(line) for line in (output / 'dense-paired.jsonl').read_text().splitlines()]
assert len(records) == 156
metrics = ['setup_ms', 'generation_ms', 'encoding_ms', 'verification_ms', 'queue_p95_ms',
           'total_ms', 'peak_rss_kib', 'setup_bytes', 'client_bytes', 'proof_bytes',
           'verifier_bytes', 'request_bytes', 'response_bytes']
groups = {}
identities = {}
for record in records:
    assert record['exit_code'] == 0
    value = json.loads(record['stdout'].splitlines()[0])
    value['peak_rss_kib'] = int(record['stderr'].strip().removeprefix('peak_rss_kib='))
    variant = record['variant']
    assert variant in ('balanced', 'dense')
    assert value['proof_format'] == ('linear_dense' if variant == 'dense' else 'linear')
    assert value['accepted'] == value['actual_clients'] - value['invalid_clients']
    assert value['batch_size'] == value['actual_clients'] and value['max_clients'] == 1000
    assert record['binary_sha256'] == identities.setdefault(variant, record['binary_sha256'])
    key = (value['actual_clients'], value['length'], value['invalid_clients'], variant)
    repetitions = groups.setdefault(key, {})
    assert record['repetition'] not in repetitions
    repetitions[record['repetition']] = value

rows = []
for key, repetitions in groups.items():
    assert set(repetitions) == set(range(6))
    row = dict(zip(['clients', 'length', 'invalid', 'variant'], key))
    for metric in metrics:
        samples = [value[metric] for value in repetitions.values()]
        row[metric] = statistics.median(samples)
        row[metric + '_min'] = min(samples)
        row[metric + '_max'] = max(samples)
    rows.append(row)
assert len(rows) == 26
with (output / 'summary.csv').open('w', newline='', encoding='utf-8') as handle:
    writer = csv.DictWriter(handle, fieldnames=rows[0].keys())
    writer.writeheader()
    writer.writerows(rows)

comparisons = []
for dense in rows:
    if dense['variant'] != 'dense':
        continue
    scenario = (dense['clients'], dense['length'], dense['invalid'])
    balanced = next(row for row in rows if
                    (row['clients'], row['length'], row['invalid'], row['variant']) == (*scenario, 'balanced'))
    comparison = dict(zip(['clients', 'length', 'invalid'], scenario))
    for metric in metrics:
        comparison[metric + '_change_pct'] = 100 * (dense[metric] / balanced[metric] - 1)
    for metric in ['setup_bytes', 'request_bytes', 'response_bytes']:
        assert dense[metric] == balanced[metric]
    for metric in ['client_bytes', 'proof_bytes', 'verifier_bytes']:
        assert dense[metric] < balanced[metric]
    paired = [100 * (groups[(*scenario, 'dense')][repetition]['total_ms'] /
                      groups[(*scenario, 'balanced')][repetition]['total_ms'] - 1)
              for repetition in range(6)]
    comparison['paired_total_change_pct_median'] = statistics.median(paired)
    comparison['paired_total_change_pct_min'] = min(paired)
    comparison['paired_total_change_pct_max'] = max(paired)
    comparison['rss_change_kib'] = dense['peak_rss_kib'] - balanced['peak_rss_kib']
    comparisons.append(comparison)
    print('| ' + ' | '.join(str(value) for value in scenario) + ' | ' +
          ' | '.join(f'{comparison[metric + "_change_pct"]:+.2f}%' for metric in
                     ['generation_ms', 'encoding_ms', 'verification_ms', 'total_ms', 'peak_rss_kib']) + ' |')
(output / 'comparisons.json').write_text(json.dumps({'binary_sha256': identities,
    'scenarios': comparisons}, indent=2) + '\n', encoding='utf-8')
print(json.dumps({metric: [min(row[metric] for row in comparisons), max(row[metric] for row in comparisons)]
                 for metric in comparisons[0] if metric.endswith('_change_pct') or metric == 'rss_change_kib'}, indent=2))
