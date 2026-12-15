import os
from pathlib import Path
import subprocess
import tarfile

root = Path('/mnt/willow-build')
workspace = root / 'baseline'
files = ['willow/crypto/zk_linear_ip.rs', 'willow/crypto/zk_rlwe_relation.rs',
         'willow/crypto/linear_ip_serialization.rs', 'willow/benches/shell_benchmarks.rs']
env = dict(os.environ, LD_LIBRARY_PATH=str(root / 'bazel/a7c60d5f95a1d690c3db523dd1ed0e13/external/rules_rust++rust+rust_linux_x86_64__x86_64-unknown-linux-gnu__stable_tools/lib'))
subprocess.run([str(root / 'rustfmt/rustfmt-preview/bin/rustfmt'), '--edition', '2021',
                '--config', 'use_small_heuristics=Max', *files], cwd=workspace, env=env, check=True)
with tarfile.open(root / 'willow-balance2-formatted.tar', 'w') as archive:
    for name in files:
        archive.add(workspace / name, arcname=name)
# Remove only literal-backslash archive entries created by this task's failed
# Windows-to-Linux baseline transfer. The valid source paths are separate files.
for name in ['shell_wrapper/BUILD', 'shell_wrapper/shell_types.cc', 'shell_wrapper/shell_types_test.cc',
             'willow/benches/run_course_experiments.py', *files]:
    stray = workspace / name.replace('/', '\\')
    assert stray.parent == workspace
    if stray.is_file():
        stray.unlink()
for name in ['bin/balance2-dense-harness-experiment', 'logs/balance2-dense-harness-identity.json',
             'logs/balance2-dense-harness-build.log', 'logs/balance2-perf.data']:
    (root / name).unlink(missing_ok=True)
print('Formatted four Rust sources and removed task-owned failed-transfer artifacts.')
