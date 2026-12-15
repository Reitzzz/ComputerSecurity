"""Validate final experiment records and reproduce the report statistics."""

import csv
import json
from pathlib import Path
import random
import statistics


directory = Path(__file__).resolve().parent
config = json.loads((directory / "final-config.json").read_text(encoding="utf-8"))
records = [json.loads(line) for line in (directory / "final-paired.jsonl").read_text(encoding="utf-8").splitlines()]
scenarios = [tuple(case) for case in config["scenarios"]]
variants = {variant["name"]: variant for variant in config["variants"]}
repetitions = config["repetitions"]
assert len(records) == len(scenarios) * len(variants) * repetitions
metrics = [
    "setup_ms", "generation_ms", "encoding_ms", "verification_ms", "queue_p95_ms", "total_ms",
    "peak_rss_kib", "setup_bytes", "client_bytes", "proof_bytes", "verifier_bytes", "request_bytes", "response_bytes",
]
groups = {}
identities = {}
for record in records:
    scenario = tuple(record["scenario"])
    variant = record["variant"]
    assert scenario in scenarios and variant in variants
    assert record["exit_code"] == 0
    assert record["binary_sha256"] == identities.setdefault(variant, record["binary_sha256"])
    value = json.loads(record["stdout"].splitlines()[0])
    value["peak_rss_kib"] = int(record["stderr"].strip().removeprefix("peak_rss_kib="))
    clients, length, invalid, pattern = scenario
    assert (value["actual_clients"], value["length"], value["invalid_clients"]) == (clients, length, invalid)
    assert value["accepted"] == clients - invalid and value["max_clients"] == 1000
    assert value["proof_format"] == variants[variant]["proof_format"]
    expected_batch = clients if variants[variant]["batch_size"] == "clients" else variants[variant]["batch_size"]
    assert value["batch_size"] == expected_batch
    command = record["command"]
    actual_pattern = command[command.index("--invalid-pattern") + 1] if "--invalid-pattern" in command else "prefix"
    assert actual_pattern == pattern
    samples = groups.setdefault((scenario, variant), {})
    assert record["repetition"] not in samples
    samples[record["repetition"]] = value

rows = []
for scenario in scenarios:
    for variant in variants:
        samples = groups[(scenario, variant)]
        assert set(samples) == set(range(repetitions))
        row = dict(zip(["clients", "length", "invalid", "pattern"], scenario))
        row["variant"] = variant
        for metric in metrics:
            values = [samples[index][metric] for index in range(repetitions)]
            row[metric] = statistics.median(values)
            row[metric + "_min"] = min(values)
            row[metric + "_max"] = max(values)
        rows.append(row)
    for repetition in range(repetitions):
        current = groups[(scenario, "current")][repetition]
        dense = groups[(scenario, "dense")][repetition]
        upstream = groups[(scenario, "upstream")][repetition]
        for metric in [name for name in metrics if name.endswith("_bytes")]:
            assert current[metric] == dense[metric]
        for metric in ["setup_bytes", "request_bytes", "response_bytes"]:
            assert current[metric] == upstream[metric]
        for metric in ["client_bytes", "proof_bytes", "verifier_bytes"]:
            assert current[metric] < upstream[metric]

with (directory / "summary.csv").open("w", encoding="utf-8", newline="") as output:
    writer = csv.DictWriter(output, fieldnames=rows[0])
    writer.writeheader()
    writer.writerows(rows)

rng = random.Random(20261115)


def paired_bootstrap_interval(before, after, generator):
    changes = []
    for _ in range(5000):
        indices = [generator.randrange(len(before)) for _ in before]
        changes.append(100 * (statistics.median(after[index] for index in indices) /
                              statistics.median(before[index] for index in indices) - 1))
    changes.sort()
    return [changes[124], changes[4874]]


comparisons = []
timings = ["setup_ms", "generation_ms", "encoding_ms", "verification_ms", "total_ms", "peak_rss_kib"]
for scenario in scenarios:
    for baseline in ["upstream", "dense"]:
        comparison = dict(zip(["clients", "length", "invalid", "pattern"], scenario))
        comparison["baseline"] = baseline
        for metric in metrics:
            before = [groups[(scenario, baseline)][index][metric] for index in range(repetitions)]
            after = [groups[(scenario, "current")][index][metric] for index in range(repetitions)]
            comparison[metric + "_change_pct"] = 100 * (statistics.median(after) / statistics.median(before) - 1)
            if metric in timings:
                comparison[metric + "_paired_bootstrap_95_pct"] = paired_bootstrap_interval(before, after, rng)
                comparison[metric + "_paired_changes_pct"] = [100 * (a / b - 1) for a, b in zip(after, before)]
        comparisons.append(comparison)

result = {
    "records": len(records), "scenarios": len(scenarios), "repetitions": repetitions,
    "binary_sha256": identities,
    "interval_method": "5000 paired resamples, ratio of medians, percentile interval, seed 20261115",
    "comparisons": comparisons,
}
(directory / "comparisons.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
for baseline in ["upstream", "dense"]:
    subset = [comparison for comparison in comparisons if comparison["baseline"] == baseline]
    print(json.dumps({"baseline": baseline, "range_pct": {
        metric: [min(row[metric + "_change_pct"] for row in subset), max(row[metric + "_change_pct"] for row in subset)]
        for metric in timings
    }}))

diagnostic_records = [json.loads(line) for line in (directory / "diagnostic-paired.jsonl").read_text(encoding="utf-8").splitlines()]
assert len(diagnostic_records) == 36
diagnostic = []
for scenario in dict.fromkeys(tuple(record["scenario"]) for record in diagnostic_records):
    comparison = {"scenario": scenario}
    samples = {}
    for variant in ["dense", "current"]:
        selected = [record for record in diagnostic_records if tuple(record["scenario"]) == scenario and record["variant"] == variant]
        assert {record["repetition"] for record in selected} == set(range(6))
        assert all(record["exit_code"] == 0 for record in selected)
        samples[variant] = []
        for record in selected:
            value = json.loads(record["stdout"].splitlines()[0])
            value["peak_rss_kib"] = int(record["stderr"].strip().removeprefix("peak_rss_kib="))
            samples[variant].append(value)
    for metric in ["encoding_ms", "total_ms", "peak_rss_kib"]:
        medians = [statistics.median(value[metric] for value in samples[variant]) for variant in samples]
        comparison[metric] = {"dense": medians[0], "current": medians[1], "change_pct": 100 * (medians[1] / medians[0] - 1)}
    diagnostic.append(comparison)
(directory / "diagnostic-summary.json").write_text(json.dumps(diagnostic, indent=2) + "\n", encoding="utf-8")

decoder_records = [json.loads(line) for line in (directory / "decoder-paired.jsonl").read_text(encoding="utf-8").splitlines()]
assert len(decoder_records) == 12 and all(record["exit_code"] == 0 for record in decoder_records)
decoder = {}
for variant in ["growth", "preallocated"]:
    selected = [record for record in decoder_records if record["variant"] == variant]
    assert {record["repetition"] for record in selected} == set(range(6))
    assert len({record["capacity"] for record in selected}) == 1
    decoder[variant] = {
        "decode_500_ms": statistics.median(record["decode_500_ms"] for record in selected),
        "capacity": selected[0]["capacity"], "allocated_bytes": selected[0]["capacity"] * 32,
    }
decoder["change_pct"] = 100 * (decoder["preallocated"]["decode_500_ms"] / decoder["growth"]["decode_500_ms"] - 1)
decoder["saved_bytes"] = decoder["growth"]["allocated_bytes"] - decoder["preallocated"]["allocated_bytes"]
(directory / "decoder-summary.json").write_text(json.dumps(decoder, indent=2) + "\n", encoding="utf-8")

codec_config = json.loads((directory / "full-codec-config.json").read_text(encoding="utf-8"))
codec_records = [json.loads(line) for line in (directory / "full-codec-paired.jsonl").read_text(encoding="utf-8").splitlines()]
assert len(codec_records) == 36 and all(record["exit_code"] == 0 for record in codec_records)
codec_summary = []
codec_rng = random.Random(20261115)
for scenario in codec_config["scenarios"]:
    samples = {}
    for variant in ["growth", "preallocated"]:
        selected = [record for record in codec_records if record["scenario"] == scenario and record["variant"] == variant]
        assert {record["repetition"] for record in selected} == set(range(6))
        samples[variant] = []
        for record in sorted(selected, key=lambda record: record["repetition"]):
            value = json.loads(record["stdout"].splitlines()[0])
            assert value["accepted"] == scenario[0] - scenario[2]
            value["peak_rss_kib"] = int(record["stderr"].strip().removeprefix("peak_rss_kib="))
            samples[variant].append(value)
    for before, after in zip(samples["growth"], samples["preallocated"]):
        for metric in [name for name in metrics if name.endswith("_bytes")]:
            assert before[metric] == after[metric]
    comparison = {"scenario": scenario}
    for metric in ["encoding_ms", "verification_ms", "total_ms", "peak_rss_kib"]:
        before = [value[metric] for value in samples["growth"]]
        after = [value[metric] for value in samples["preallocated"]]
        comparison[metric] = {
            "growth": statistics.median(before), "preallocated": statistics.median(after),
            "change_pct": 100 * (statistics.median(after) / statistics.median(before) - 1),
            "paired_bootstrap_95_pct": paired_bootstrap_interval(before, after, codec_rng),
        }
    codec_summary.append(comparison)
(directory / "full-codec-summary.json").write_text(json.dumps(codec_summary, indent=2) + "\n", encoding="utf-8")
print(json.dumps({"full_codec_ablation": codec_summary}))
