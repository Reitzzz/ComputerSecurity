import csv
import json
from pathlib import Path
import statistics

import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt

output = Path(__file__).resolve().parent
records = [json.loads(line) for name in ['balanced-final-paired.jsonl', 'balanced-small-final-paired.jsonl']
           for line in (output / name).read_text().splitlines()]
assert len(records) == 117
groups = {}
metrics = ['setup_ms', 'generation_ms', 'encoding_ms', 'verification_ms', 'queue_p95_ms', 'total_ms', 'peak_rss_kib', 'setup_bytes', 'client_bytes', 'proof_bytes', 'verifier_bytes', 'request_bytes', 'response_bytes']
for record in records:
    assert record['exit_code'] == 0
    value = json.loads(record['stdout'].splitlines()[0])
    value['peak_rss_kib'] = int(record['stderr'].strip().split('=')[-1])
    assert value['accepted'] == value['actual_clients'] - value['invalid_clients']
    key = (value['actual_clients'], value['length'], value['invalid_clients'], record['variant'], value['batch_size'])
    groups.setdefault(key, []).append(value)
rows = []
medians = {}
for key, values in groups.items():
    assert len(values) == 3
    row = dict(zip(['clients', 'length', 'invalid', 'variant', 'batch_size'], key))
    for metric in metrics:
        samples = [value[metric] for value in values]
        row[metric] = statistics.median(samples)
        row[metric + '_min'] = min(samples)
        row[metric + '_max'] = max(samples)
    rows.append(row)
    medians[key] = row
with (output / 'summary.csv').open('w', newline='', encoding='utf-8') as handle:
    writer = csv.DictWriter(handle, fieldnames=rows[0].keys())
    writer.writeheader()
    writer.writerows(rows)
table = []
ratios = []
for key, candidate in medians.items():
    clients, length, invalid, variant, batch = key
    if variant != 'balanced' or batch != clients:
        continue
    baseline = medians[(clients, length, invalid, 'upstream', 1)]
    assert all(candidate[m] == baseline[m] for m in ['setup_bytes', 'client_bytes', 'proof_bytes', 'verifier_bytes', 'request_bytes', 'response_bytes'])
    ratios.append((f'{clients}/{invalid}' + (' L100k' if length == 100000 else ''), [100 * candidate[m] / baseline[m] for m in ['generation_ms', 'verification_ms', 'total_ms']]))
    changes = [100 * (candidate[m] / baseline[m] - 1) for m in ['generation_ms', 'verification_ms', 'total_ms', 'peak_rss_kib']]
    table.append(f'| {clients} | {length} | {invalid} | ' + ' | '.join(f'{change:+.1f}%' for change in changes) + ' |')
plt.rcParams.update({'font.family': 'DejaVu Sans', 'font.size': 10})
figure, axes = plt.subplots(1, 3, figsize=(12, 4.8), sharey=True, layout='constrained')
for index, (axis, title, color) in enumerate(zip(axes, ['Generation', 'Verification', 'Complete aggregation'], ['#1c6578', '#267f62', '#526391'])):
    axis.barh(range(len(ratios)), [values[index] for _, values in ratios], color=color, height=0.62)
    axis.axvline(100, color='#555555', linestyle='--', linewidth=1)
    axis.set_title(title)
    axis.set_xlabel('Time relative to upstream (%)')
    axis.set_yticks(range(len(ratios)), [label for label, _ in ratios])
    axis.set_xlim(0, max(110, max(values[index] for _, values in ratios) + 5))
    axis.spines[['top', 'right']].set_visible(False)
axes[0].invert_yaxis()
axes[0].set_ylabel('Clients / invalid clients')
figure.savefig(output / 'performance.png', dpi=180)
print('\n'.join(table))
print('SUMMARY RECORDS', len(rows))
