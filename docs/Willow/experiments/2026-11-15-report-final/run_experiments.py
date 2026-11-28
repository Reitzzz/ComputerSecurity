"""Run interleaved Willow binaries against an explicit scenario manifest."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("config", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    config = json.loads(args.config.read_text(encoding="utf-8"))
    variants = config["variants"]
    hashes = {
        variant["name"]: hashlib.sha256(Path(variant["binary"]).read_bytes()).hexdigest()
        for variant in variants
    }
    with args.output.open("x", encoding="utf-8") as output:
        for clients, length, invalid, pattern in config["scenarios"]:
            for repetition in range(config["repetitions"]):
                offset = repetition % len(variants)
                for variant in variants[offset:] + variants[:offset]:
                    batch = clients if variant["batch_size"] == "clients" else variant["batch_size"]
                    command = [
                        "/usr/bin/time", "-f", "peak_rss_kib=%M",
                        variant["binary"], "--handler", "experiment",
                        "--actual-clients", str(clients), "--input-length", str(length),
                        "--invalid-clients", str(invalid), "--batch-size", str(batch),
                        "--max-num-clients", "1000",
                    ]
                    if pattern != "prefix":
                        command.extend(["--invalid-pattern", pattern])
                    result = subprocess.run(command, capture_output=True, text=True, encoding="utf-8")
                    record = {
                        "variant": variant["name"], "repetition": repetition,
                        "scenario": [clients, length, invalid, pattern],
                        "command": command, "binary_sha256": hashes[variant["name"]],
                        "timestamp_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                        "exit_code": result.returncode, "stdout": result.stdout, "stderr": result.stderr,
                    }
                    output.write(json.dumps(record) + "\n")
                    output.flush()
                    result.check_returncode()
                    metrics = json.loads(result.stdout.splitlines()[0])
                    assert metrics["accepted"] == clients - invalid, record
                    assert metrics["actual_clients"] == clients, record
                    assert metrics["length"] == length, record
                    assert metrics["batch_size"] == batch, record
                    assert metrics["proof_format"] == variant["proof_format"], record
                    print(json.dumps({
                        "variant": variant["name"], "scenario": record["scenario"],
                        "repetition": repetition, "encoding_ms": metrics["encoding_ms"],
                        "total_ms": metrics["total_ms"],
                    }), flush=True)


if __name__ == "__main__":
    main()
