import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import time

root = Path(__file__).resolve().parent / 'run'
os.umask(0o077)
while not list((root / 'results').glob('*.json')):
    if (root / 'PAUSE').exists():
        raise SystemExit('Paused')
    time.sleep(30)
if (root/'submission').exists():
    raise SystemExit('Submission directory exists; refusing to overwrite reviewed release artifacts.')
report, = (root / 'results').glob('*.json')
result = json.loads(report.read_text())
assert (root/'solve.done').exists() and result['total_instances'] == 300
assert not list((root/'grading').glob('*/blocked.json'))
assert not result['error_instances'] and not result['infra_failure_instances']
rid = 'aries-lite-test-' + hashlib.sha256(os.fsencode(root)).hexdigest()[:16]
logs = root/'logs'/'run_evaluation'/rid
trajs = root/'staging-trajs'; trajs.mkdir(exist_ok=True)
predictions = []
for pred in sorted((root/'attempts').glob('*/prediction.jsonl')):
    p = json.loads(pred.read_text()); iid = p['instance_id']
    assert (root/'verdicts'/f'{iid}.json').is_file()
    trace = pred.parent/'trajectory.jsonl'; assert trace.stat().st_size > 0
    shutil.copyfile(trace, trajs/f'{iid}.jsonl')
    predictions.append(p)
assert len(predictions) == result['submitted_instances']
out = root/'all_preds.jsonl'
out.write_text(''.join(json.dumps(p)+'\n' for p in predictions))
subprocess.run([str(root/'.submit-venv/bin/swebench'), 'submit','package', str(logs),'-s','lite','-p',str(out),'--trajs',str(trajs),'-o',str(root/'submission')],cwd=root,env=dict(os.environ,HF_HOME=str(root/'.hf-public'),XDG_CACHE_HOME=str(root/'.tool-cache')),check=True)
print('Packaged locally only. Review public artifacts, report, authors and credentials before publishing.')
