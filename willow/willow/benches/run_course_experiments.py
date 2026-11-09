"""Run complete aggregation experiments with a previously built benchmark binary."""

import argparse
import json
from pathlib import Path
import subprocess
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--proof-format", choices=["linear", "compact"], required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--repetitions", type=int, default=3)
    parser.add_argument("--individual-only", action="store_true")
    args = parser.parse_args()
    if args.repetitions < 1:
        parser.error("--repetitions must be positive")
    binary = str(args.binary.resolve(strict=True))
    args.output.parent.mkdir(parents=True, exist_ok=True)
    scenarios = [
        (16, 1000, batch, invalid)
        for invalid in [0, 1, 4]
        for batch in [1, 16]
    ] + [
        (64, 1000, 1, 0), (64, 1000, 64, 0),
        (64, 1000, 1, 1), (64, 1000, 64, 1),
        (8, 100_000, 1, 0), (8, 100_000, 8, 0),
    ]
    for clients, length, batch, invalid in scenarios:
        if args.individual_only and batch != 1:
            continue
        for repetition in range(args.repetitions):
            command = [
                "/usr/bin/time", "-f", "peak_rss_kib=%M", binary,
                "--handler", "experiment", "--actual-clients", str(clients),
                "--input-length", str(length), "--batch-size", str(batch),
                "--invalid-clients", str(invalid), "--max-num-clients", "1000",
            ]
            completed = subprocess.run(command, capture_output=True, text=True)
            record = {
                "timestamp": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "proof_format": args.proof_format, "repetition": repetition,
                "command": command, "exit_code": completed.returncode,
                "stdout": completed.stdout, "stderr": completed.stderr,
            }
            with args.output.open("a", encoding="utf-8") as output:
                output.write(json.dumps(record) + "\n")
            completed.check_returncode()
            metrics = json.loads(completed.stdout.splitlines()[0])
            if metrics["proof_format"] != args.proof_format:
                raise ValueError(f"Expected {args.proof_format}, binary produced {metrics['proof_format']}")
            print(json.dumps({"proof_format": args.proof_format, "repetition": repetition, **metrics}), flush=True)


if __name__ == "__main__":
    main()
