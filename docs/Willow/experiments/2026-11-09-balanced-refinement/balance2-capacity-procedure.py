import json
import os
from pathlib import Path
import subprocess

root = Path('/mnt/willow-build')
workspace = root / 'baseline'
source = workspace / 'willow/crypto/linear_ip_serialization.rs'
original = source.read_bytes()
text = original.decode().replace('\r\n', '\n')
start = text.index('        2 if proto.a().is_empty()')
end = text.index('        _ => return Err', start)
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
fn inspect_decoded_response_capacity() {
    let proof = LinearInnerProductProof {
        a_: vec![Scalar::ONE; 12704],
        delta_: Scalar::ONE,
        c_: Scalar::ONE,
        R: CompressedRistretto([0u8; 32]),
    };
    let decoded = linear_inner_product_proof_from_proto(linear_inner_product_proof_to_proto(&proof)).unwrap();
    assert_eq!(decoded.a_, proof.a_);
    println!("response_length={} capacity={} allocated_bytes={}", decoded.a_.len(),
        decoded.a_.capacity(), decoded.a_.capacity() * std::mem::size_of::<Scalar>());
}
'''
env = dict(os.environ, CARGO_HOME=str(root / 'cargo'), RUSTUP_HOME=str(root / 'rustup'))
command = [str(root / 'bin/bazel'), '--output_user_root=' + str(root / 'bazel'),
           '--host_jvm_args=-Xmx1024m', 'test', '-c', 'opt', '--jobs=2', '--local_resources=memory=2048',
           '--repository_cache=' + str(root / 'repository-cache'), '--distdir=' + str(root / 'downloads'),
           '--test_output=all', '--nocache_test_results', '--test_arg=inspect_decoded_response_capacity',
           '--test_arg=--nocapture', '//willow/crypto:linear_ip_serialization_test']
try:
    for name, body in [('previous', text[:start] + previous + text[end:]), ('current', text)]:
        source.write_text(body + probe)
        result = subprocess.run(command, cwd=workspace, env=env, capture_output=True, text=True)
        (root / 'logs' / ('balance2-capacity-' + name + '.log')).write_text(result.stdout + result.stderr)
        result.check_returncode()
        values = [line for line in (result.stdout + result.stderr).splitlines() if 'response_length=' in line]
        assert len(values) == 1
        print(json.dumps({'variant': name, 'allocation': values[0]}), flush=True)
finally:
    source.write_bytes(original)
assert source.read_bytes() == original
