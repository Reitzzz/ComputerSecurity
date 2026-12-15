import json
from pathlib import Path
import subprocess
logs=Path('/mnt/willow-build/logs/report-final-20261115')
steps=[['python3',str(logs/'probe_decoder.py')],['python3',str(logs/'build_baseline.py'),str(logs/'willow-report-upstream-overlay.tar.gz'),str(logs)],['python3',str(logs/'verify_current.py')],['python3',str(logs/'run_experiments.py'),str(logs/'final-config.json'),str(logs/'final-paired.jsonl')]]
for command in steps:
    stage=Path(command[1]).stem
    (logs/'pipeline-status.json').write_text(json.dumps({'status':'running','stage':stage})+'\n')
    print(json.dumps({'started':stage}),flush=True)
    with (logs/(stage+'-progress.log')).open('x') as output:
        result=subprocess.run(command,stdout=output,stderr=subprocess.STDOUT)
    if result.returncode:
        (logs/'pipeline-status.json').write_text(json.dumps({'status':'failed','stage':stage,'exit_code':result.returncode})+'\n')
        print((logs/(stage+'-progress.log')).read_text()[-3000:],flush=True)
        result.check_returncode()
    print(json.dumps({'completed':stage}),flush=True)
(logs/'pipeline-status.json').write_text(json.dumps({'status':'complete'})+'\n')
