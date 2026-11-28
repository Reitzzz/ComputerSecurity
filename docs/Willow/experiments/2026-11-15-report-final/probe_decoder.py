"""Compare actual decoding with and without response-vector preallocation.

The temporary Rust test is removed before this procedure returns. Build both
test binaries before measuring, and interleave their execution order.
"""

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
start = text.index("        2 if proto.a().is_empty()")
end = text.index("        _ => return Err", start)
previous = '''        2 if proto.a().is_empty() && proto.a_packed().len() % 32 == 0 => proto
            .a_packed()
            .chunks_exact(32)
            .map(|bytes| {
                Option::<Scalar>::from(Scalar::from_canonical_bytes(bytes.try_into().unwrap()))
                    .ok_or_else(|| status::invalid_argument("a_ contains a noncanonical scalar"))
            })
            .collect::<Result<Vec<_>, _>>()?,
'''
probe = '''
#[test]
fn report_decoder_probe() {
    let proof = LinearInnerProductProof {
        a_: (0..12704).map(|i| Scalar::from_bytes_mod_order_wide(&[(i % 251) as u8; 64])).collect(),
        delta_: Scalar::ONE,
        c_: Scalar::ONE,
        R: CompressedRistretto([0u8; 32]),
    };
    let proto = linear_inner_product_proof_to_proto(&proof);
    let decoded = linear_inner_product_proof_from_proto(proto.as_view()).unwrap();
    assert_eq!(decoded.a_, proof.a_);
    println!("REPORT_CAPACITY {}", decoded.a_.capacity());
    for _ in 0..20 {
        std::hint::black_box(linear_inner_product_proof_from_proto(std::hint::black_box(proto.as_view())).unwrap());
    }
    let start = std::time::Instant::now();
    for _ in 0..500 {
        std::hint::black_box(linear_inner_product_proof_from_proto(std::hint::black_box(proto.as_view())).unwrap());
    }
    println!("REPORT_DECODE_MS {}", start.elapsed().as_secs_f64() * 1000.0);
}
'''
command = [
    str(root / "bin/bazel"), "--output_user_root=" + str(root / "bazel"),
    "--host_jvm_args=-Xmx1024m", "build", "-c", "opt", "--jobs=2",
    "--local_resources=memory=2048", "--repository_cache=" + str(root / "repository-cache"),
    "--distdir=" + str(root / "downloads"), "//willow/crypto:linear_ip_serialization_test",
]
environment = dict(os.environ, CARGO_HOME=str(root / "cargo"), RUSTUP_HOME=str(root / "rustup"))
binaries = {}
try:
    for variant, body in [("growth", text[:start] + previous + text[end:]), ("preallocated", text)]:
        source.write_text(body + probe, encoding="utf-8")
        with (evidence / ("decoder-" + variant + "-build.log")).open("x", encoding="utf-8") as log:
            subprocess.run(
                command, cwd=workspace,
                env=environment,
                stdout=log, stderr=subprocess.STDOUT, check=True,
            )
        binary = root / "bin" / ("report-decoder-" + variant + "-test")
        query = subprocess.run(
            command[:3] + ["cquery", "-c", "opt", "--output=files", command[-1]],
            cwd=workspace, env=environment, capture_output=True, text=True, check=True,
        )
        outputs = query.stdout.strip().splitlines()
        assert len(outputs) == 1, outputs
        shutil.copy2(workspace / outputs[0], binary)
        binaries[variant] = binary
finally:
    source.write_bytes(original)
assert source.read_bytes() == original

with (evidence / "decoder-paired.jsonl").open("x", encoding="utf-8") as output:
    for repetition in range(6):
        variants = list(binaries)
        if repetition % 2:
            variants.reverse()
        for variant in variants:
            binary = binaries[variant]
            result = subprocess.run(
                [str(binary), "--exact", "report_decoder_probe", "--nocapture"],
                capture_output=True, text=True, encoding="utf-8", check=True,
            )
            values = dict(line.split() for line in result.stdout.splitlines() if line.startswith("REPORT_"))
            record = {
                "variant": variant, "repetition": repetition,
                "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
                "decode_500_ms": float(values["REPORT_DECODE_MS"]),
                "capacity": int(values["REPORT_CAPACITY"]), "length": 12704,
                "exit_code": result.returncode, "stdout": result.stdout, "stderr": result.stderr,
            }
            output.write(json.dumps(record) + "\n")
            output.flush()
            print(json.dumps({key: value for key, value in record.items() if key not in ["stdout", "stderr"]}), flush=True)
