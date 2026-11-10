import hashlib
import gzip
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile

root = Path('/mnt/willow-build')
workspace = root / 'baseline'
env = dict(os.environ, CARGO_HOME=str(root / 'cargo'), RUSTUP_HOME=str(root / 'rustup'))
bazel = [str(root / 'bin/bazel'), '--output_user_root=' + str(root / 'bazel'),
         '--host_jvm_args=-Xmx1024m', 'test', '-c', 'opt', '--jobs=2', '--local_resources=memory=2048',
         '--repository_cache=' + str(root / 'repository-cache'), '--distdir=' + str(root / 'downloads'),
         '--test_output=errors', '--nocache_test_results']

def run(command, name):
    path = root / 'logs' / name
    with path.open('w') as log:
        log.write(json.dumps(command) + '\n')
        log.flush()
        result = subprocess.run(command, cwd=workspace, env=env, stdout=log, stderr=subprocess.STDOUT)
    print(json.dumps({'log': str(path), 'exit_code': result.returncode}), flush=True)
    return result, path.read_text()

linear = workspace / 'willow/crypto/zk_linear_ip.rs'
shell = workspace / 'shell_wrapper/shell_types.cc'
mutations = [
    (shell, 'coeff = coeff >= gap ? coeff - gap : coeff + term;', 'coeff += term;',
     'crt-reduction', '//shell_wrapper:shell_types_test'),
    (linear, 'if scalar.as_bytes()[31] == 0x10 { -point } else { *point }', '*point',
     'commitment-sign', '//willow/crypto:zk_linear_innerproduct_test'),
    (linear, '''let mut weight = Scalar::random(&mut rng);
            while weight == Scalar::ZERO {
                weight = Scalar::random(&mut rng);
            }''', 'let weight = Scalar::ONE;', 'batch-weight', '//willow/crypto:zk_linear_innerproduct_test'),
    (linear, 'accepted.extend(self.isolate_failed_batch(right));',
     'accepted.extend(vec![true; right.len()]);', 'failed-half', '//willow/crypto:zk_linear_innerproduct_test'),
]
checks = []
for path, needle, replacement, name, target in mutations:
    original = path.read_bytes()
    normalized = original.decode().replace('\r\n', '\n')
    assert normalized.count(needle) == 1, name
    try:
        changed = normalized.replace(needle, replacement).encode()
        path.write_bytes(changed)
        result, log = run(bazel + [target], 'balance2-mutation-' + name + '.log')
        assert result.returncode != 0, name
        test_path = workspace / 'bazel-testlogs' / target.removeprefix('//').replace(':', '/') / 'test.log'
        test_output = test_path.read_bytes()
        assert b'test result: FAILED' in test_output or b'[  FAILED  ]' in test_output, log[-4000:]
        with gzip.open(root / 'logs' / ('balance2-mutation-' + name + '-test.log.gz'), 'wb') as output:
            output.write(test_output)
        checks.append({'mutation': name, 'target': target, 'original': needle,
                       'replacement': replacement, 'exit_code': result.returncode,
                       'original_sha256': hashlib.sha256(original).hexdigest(),
                       'mutated_sha256': hashlib.sha256(changed).hexdigest(),
                       'test_log_sha256': hashlib.sha256(test_output).hexdigest()})
    finally:
        path.write_bytes(original)
    assert path.read_bytes() == original
(root / 'logs/balance2-mutation-checks.json').write_text(json.dumps(checks, indent=2) + '\n')
targets = ['//shell_wrapper:shell_types_test', '//willow/crypto:shell_ahe_test',
           '//willow/crypto:zk_linear_innerproduct_test', '//willow/crypto:zk_rlwe_relation_test',
           '//willow/crypto:linear_ip_serialization_test', '//willow/crypto:rlwe_relation_serialization_test',
           '//willow/crypto:shell_parameters_generation_test', '//willow/crypto:shell_vahe_test',
           '//willow/protocol:default_verifier_test', '//willow/api:server_accumulator_test',
           '//willow/tests:e2e_shell', '//willow/benches:run_shell_benchmark']
result, log = run(bazel + targets, 'balance2-verified-tests.log')
print(log[-4500:], flush=True)
result.check_returncode()
binary = root / 'bin/balance2-verified-experiment'
shutil.copy2(workspace / 'bazel-bin/willow/benches/run_shell_benchmark', binary)
original_binary = root / 'bin/balance2-final-experiment'
identity = {str(path): hashlib.sha256(path.read_bytes()).hexdigest() for path in [original_binary, binary]}
(root / 'logs/balance2-verified-binary.json').write_text(json.dumps(identity, indent=2) + '\n')
print(json.dumps(identity), flush=True)
