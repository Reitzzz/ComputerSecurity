import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
root=Path('/mnt/willow-build')
workspace=root/'baseline'
logs=root/'logs/report-final-20261115'
logs.mkdir(exist_ok=True)
manifest=json.loads((logs/'host-source-sha256.json').read_text())
actual={name:hashlib.sha256((workspace/name).read_bytes().replace(b'\r\n',b'\n')).hexdigest() for name in manifest['source_sha256']}
assert actual == manifest['source_sha256'], [name for name in actual if actual[name] != manifest['source_sha256'][name]]
(logs/'source-check.json').write_text(json.dumps(manifest,indent=2)+'\n')
cache={str(p.relative_to(root/'repository-cache')):{'bytes':p.stat().st_size,'sha256':hashlib.sha256(p.read_bytes()).hexdigest()} for p in (root/'repository-cache').rglob('*') if p.is_file()}
(logs/'resources-before.json').write_text(json.dumps({'cache':cache,'apt_history_sha256':hashlib.sha256(Path('/var/log/apt/history.log').read_bytes()).hexdigest(),'uname':subprocess.check_output(['uname','-a'],text=True),'memory':subprocess.check_output(['free','-b'],text=True),'disk':subprocess.check_output(['df','-B1',str(root)],text=True)},indent=2)+'\n')
targets=['//shell_wrapper:shell_types_test','//willow/crypto:shell_ahe_test','//willow/crypto:zk_linear_innerproduct_test','//willow/crypto:zk_rlwe_relation_test','//willow/crypto:linear_ip_serialization_test','//willow/crypto:rlwe_relation_serialization_test','//willow/crypto:shell_parameters_generation_test','//willow/crypto:shell_vahe_test','//willow/protocol:default_verifier_test','//willow/api:server_accumulator_test','//willow/tests:e2e_shell']
command=[str(root/'bin/bazel'),'--output_user_root='+str(root/'bazel'),'--host_jvm_args=-Xmx1024m','test','-c','opt','--jobs=2','--local_resources=memory=2048','--repository_cache='+str(root/'repository-cache'),'--distdir='+str(root/'downloads'),'--test_output=errors','--nocache_test_results',*targets,'//willow/benches:run_shell_benchmark']
with (logs/'current-tests.log').open('x') as log:
    log.write(json.dumps(command)+'\n')
    log.flush()
    result=subprocess.run(command,cwd=workspace,env=dict(os.environ,CARGO_HOME=str(root/'cargo'),RUSTUP_HOME=str(root/'rustup')),stdout=log,stderr=subprocess.STDOUT)
print(json.dumps({'test_exit_code':result.returncode,'log':str(logs/'current-tests.log')}),flush=True)
result.check_returncode()
binary=root/'bin/report-current-experiment'
shutil.copy2(workspace/'bazel-bin/willow/benches/run_shell_benchmark',binary)
identity={'binary':str(binary),'sha256':hashlib.sha256(binary.read_bytes()).hexdigest(),'previous_postfmt_sha256':hashlib.sha256((root/'bin/balance2-postfmt-experiment').read_bytes()).hexdigest(),'source_sha256':actual}
(logs/'current-identity.json').write_text(json.dumps(identity,indent=2)+'\n')
print(json.dumps({key:value for key,value in identity.items() if key != 'source_sha256'}),flush=True)
subprocess.run(['python3',str(logs/'run_experiments.py'),str(logs/'diagnostic-config.json'),str(logs/'diagnostic-paired.jsonl')],check=True)
(logs/'initial-status.json').write_text(json.dumps({'status':'complete'})+'\n')
