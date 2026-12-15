"""Verify the current implementation and its configured decryptor boundary."""

import hashlib
import json
import os
from pathlib import Path
import subprocess


root = Path("/mnt/willow-build")
workspace = root / "baseline"
evidence = root / "logs/report-final-20261115"
environment = dict(os.environ, CARGO_HOME=str(root / "cargo"), RUSTUP_HOME=str(root / "rustup"))
command = [
    str(root / "bin/bazel"), "--output_user_root=" + str(root / "bazel"),
    "--host_jvm_args=-Xmx1024m", "test", "-c", "opt", "--jobs=2",
    "--local_resources=memory=2048", "--repository_cache=" + str(root / "repository-cache"),
    "--distdir=" + str(root / "downloads"), "--test_output=all", "--nocache_test_results",
]
source = workspace / "willow/tests/e2e_shell.rs"
original = source.read_bytes()
probe = b'''
#[test]
fn report_ahe_decryptor_boundary() {
    assert!(shell_parameters::create_shell_ahe_config(1).is_ok());
    for count in [2, 100] {
        let result = shell_parameters::create_shell_ahe_config(count);
        assert!(result.is_err());
        assert!(format!("{:?}", result).contains("cannot be larger than 1"));
    }
}
'''
try:
    source.write_bytes(original + probe)
    with (evidence / "decryptor-boundary.log").open("x", encoding="utf-8") as log:
        subprocess.run(
            command + ["--test_arg=report_ahe_decryptor_boundary", "//willow/tests:e2e_shell"],
            cwd=workspace, env=environment, stdout=log, stderr=subprocess.STDOUT, check=True,
        )
finally:
    source.write_bytes(original)
assert source.read_bytes() == original

targets = [
    "//shell_wrapper:shell_types_test", "//willow/crypto:shell_ahe_test",
    "//willow/crypto:zk_linear_innerproduct_test", "//willow/crypto:zk_rlwe_relation_test",
    "//willow/crypto:linear_ip_serialization_test", "//willow/crypto:rlwe_relation_serialization_test",
    "//willow/crypto:shell_parameters_generation_test", "//willow/crypto:shell_vahe_test",
    "//willow/protocol:default_verifier_test", "//willow/api:server_accumulator_test",
    "//willow/tests:e2e_shell", "//willow/api:aggregation_config_test",
    "//willow/api:client_test_cc", "//willow/api:coordinator_rust_test",
    "//willow/api:coordinator_test", "//willow/api:api_e2e_test",
]
with (evidence / "final-tests.log").open("x", encoding="utf-8") as log:
    log.write(json.dumps(command + targets) + "\n")
    log.flush()
    subprocess.run(
        command + targets + ["//willow/benches:run_shell_benchmark"],
        cwd=workspace, env=environment, stdout=log, stderr=subprocess.STDOUT, check=True,
    )
manifest = json.loads((evidence / "host-source-sha256.json").read_text(encoding="utf-8"))
actual = {
    name: hashlib.sha256((workspace / name).read_bytes().replace(b"\r\n", b"\n")).hexdigest()
    for name in manifest["source_sha256"]
}
assert actual == manifest["source_sha256"]
binary = root / "bin/report-current-experiment"
rebuilt = workspace / "bazel-bin/willow/benches/run_shell_benchmark"
assert hashlib.sha256(binary.read_bytes()).digest() == hashlib.sha256(rebuilt.read_bytes()).digest()
(evidence / "final-verification.json").write_text(json.dumps({
    "test_targets": targets, "decryptor_boundary": {"accept": [1], "reject": [2, 100]},
    "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
    "source_sha256": actual, "temporary_probes_removed": True,
}, indent=2) + "\n", encoding="utf-8")
print(json.dumps({"tests_passed": len(targets), "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest()}), flush=True)
