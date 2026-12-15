"""Measure the whole protocol path with only decoder allocation changed."""

import ast
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess


root = Path("/mnt/willow-build")
workspace = root / "baseline"
evidence = root / "logs/report-final-20261115"
source = workspace / "willow/crypto/linear_ip_serialization.rs"
original = source.read_bytes()
text = original.decode("utf-8").replace("\r\n", "\n")
# Reuse the exact decoder variant from the isolated decoding experiment.
tree = ast.parse((evidence / "probe_decoder.py").read_text(encoding="utf-8"))
previous = next(ast.literal_eval(node.value) for node in tree.body
                if isinstance(node, ast.Assign) and isinstance(node.targets[0], ast.Name)
                and node.targets[0].id == "previous")
start = text.index("        2 if proto.a().is_empty()")
end = text.index("        _ => return Err", start)
command = [
    str(root / "bin/bazel"), "--output_user_root=" + str(root / "bazel"),
    "--host_jvm_args=-Xmx1024m", "test", "-c", "opt", "--jobs=2",
    "--local_resources=memory=2048", "--repository_cache=" + str(root / "repository-cache"),
    "--distdir=" + str(root / "downloads"), "--test_output=errors", "--nocache_test_results",
    "//willow/crypto:linear_ip_serialization_test", "//willow/benches:run_shell_benchmark",
]
environment = dict(os.environ, CARGO_HOME=str(root / "cargo"), RUSTUP_HOME=str(root / "rustup"))
try:
    source.write_text(text[:start] + previous + text[end:], encoding="utf-8")
    with (evidence / "full-codec-growth-build.log").open("x", encoding="utf-8") as log:
        log.write(json.dumps(command) + "\n")
        log.flush()
        subprocess.run(command, cwd=workspace, env=environment, stdout=log, stderr=subprocess.STDOUT, check=True)
    binary = root / "bin/report-codec-growth-experiment"
    shutil.copy2(workspace / "bazel-bin/willow/benches/run_shell_benchmark", binary)
    (evidence / "full-codec-growth-identity.json").write_text(json.dumps({
        "binary": str(binary), "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
        "decoder_sha256": hashlib.sha256(source.read_bytes()).hexdigest(),
        "original_decoder_sha256": hashlib.sha256(original).hexdigest(),
    }, indent=2) + "\n", encoding="utf-8")
finally:
    source.write_bytes(original)
assert source.read_bytes() == original

config = {
    "repetitions": 6,
    "variants": [
        {"name": "growth", "binary": str(binary), "batch_size": "clients", "proof_format": "linear_dense"},
        {"name": "preallocated", "binary": str(root / "bin/report-current-experiment"), "batch_size": "clients", "proof_format": "linear_dense"},
    ],
    "scenarios": [[16, 1000, 15, "prefix"], [64, 1000, 32, "prefix"], [64, 1000, 1, "suffix"]],
}
(evidence / "full-codec-config.json").write_text(json.dumps(config, indent=2) + "\n", encoding="utf-8")
subprocess.run([
    "python3", str(evidence / "run_experiments.py"), str(evidence / "full-codec-config.json"),
    str(evidence / "full-codec-paired.jsonl"),
], check=True)
with (evidence / "post-ablation-build.log").open("x", encoding="utf-8") as log:
    subprocess.run(command, cwd=workspace, env=environment, stdout=log, stderr=subprocess.STDOUT, check=True)
assert hashlib.sha256((workspace / "bazel-bin/willow/benches/run_shell_benchmark").read_bytes()).digest() == hashlib.sha256((root / "bin/report-current-experiment").read_bytes()).digest()
