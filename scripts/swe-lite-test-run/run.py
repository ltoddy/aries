import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import time
import traceback

import pyarrow.parquet as pq

from grade import GradeError, grade
from solver import _active_model, solve

ROOT = Path(__file__).resolve().parent / 'run'
DATA = ROOT / 'test.parquet'
MODEL = 'Aries-gpt-6.2-astra'
FIELDS = ['instance_id', 'repo', 'base_commit', 'problem_statement']


def save(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix('.part')
    tmp.write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n')
    os.replace(tmp, path)


def read(path):
    return json.loads(path.read_text())


def msg(text):
    print(time.strftime('%FT%TZ', time.gmtime()), text, flush=True)


def worker_running(mode):
    try:
        with (ROOT / (mode + '.lock')).open('rb') as lock:
            fcntl.flock(lock, fcntl.LOCK_SH | fcntl.LOCK_NB)
    except FileNotFoundError:
        return False
    except BlockingIOError:
        return True
    return False


def wait_for_model(model):
    from urllib.request import Request, build_opener
    from solver import _NoRedirect

    marker = ROOT / 'model-wait.json'
    request = Request(model['base-url'].rstrip('/') + '/responses',
                      json.dumps({'model':model['model'], 'input':'Reply only with OK.', 'stream':True, 'store':False}).encode(),
                      {'Authorization':'Bearer ' + model['api-key'], 'Content-Type':'application/json', 'Accept':'text/event-stream'})
    opener = build_opener(_NoRedirect())
    save(marker, {'waiting_since':time.time()})
    try:
        for n in range(8):
            if (ROOT/'PAUSE').exists(): raise RuntimeError('pause requested')
            try:
                with opener.open(request, timeout=60) as response:
                    for line in response:
                        if not line.startswith(b'data:'): continue
                        event = json.loads(line[5:]); kind = event.get('type')
                        if kind == 'response.completed' and event.get('response', {}).get('status') == 'completed':
                            msg('model health check passed'); return
                        if kind in ('error','response.failed','response.incomplete'): break
            except (OSError, ValueError) as exc:
                msg('model health check: '+type(exc).__name__)
            if n < 7:
                msg('model unavailable; next health check in 3 minutes, no test prompt')
                time.sleep(180)
        raise RuntimeError('model health checks exhausted; paused without consuming more test instances')
    finally:
        marker.unlink(missing_ok=True)


def main(mode):
    if mode not in ('solve', 'grade', 'status'):
        raise ValueError(mode)
    rows = pq.read_table(DATA, columns=FIELDS if mode != 'grade' else None).to_pylist()
    assert len(rows) == len({r['instance_id'] for r in rows}) == 300
    assert hashlib.sha256(DATA.read_bytes()).hexdigest() == '438e281d80587aa7be470896ce410557002fde02d2ceee3e099331d308f62dd3'
    jobs = ROOT / 'attempts'
    verdicts = ROOT / 'verdicts'
    jobs.mkdir(exist_ok=True)
    verdicts.mkdir(exist_ok=True)
    if mode == 'status':
        states = [read(p) for p in jobs.glob('*/status.json')]
        grades = [read(p) for p in verdicts.glob('*.json')]
        print(json.dumps({'solve_running':worker_running('solve'),'grade_running':worker_running('grade'),'waiting_for_model':worker_running('solve') and (ROOT/'model-wait.json').exists(),'total':len(rows),'prompted':sum('prompt_reserved_at' in s for s in states),'frozen':len(list(jobs.glob('*/prediction.jsonl'))),'graded':len(grades),'resolved':sum(g['resolved'] for g in grades),'failed_attempts':[s['instance_id'] for s in states if s['status']=='failed'],'grading_blocked':[p.parent.name for p in (ROOT/'grading').glob('*/blocked.json')],'solve_process_done':(ROOT/'solve.done').exists()}, indent=2))
        return
    lock = (ROOT / (mode + '.lock')).open('a')
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    if mode == 'solve':
        model = _active_model()
        assert (model['provider'], model['model']) == ('openai','gpt-6.2-astra')
        binary_sha = hashlib.sha256(Path(shutil.which('aries')).read_bytes()).hexdigest()
        assert binary_sha == '881cbbe0372097573ef248a6a741279cc9e4f78824bf1017eeed70bb471a444b'
        if '--check-model' in sys.argv[2:]: wait_for_model(model)
        consecutive_timeouts = 0
        for row in rows:
            iid = row['instance_id']; case = jobs / iid
            if (ROOT/'PAUSE').exists(): raise RuntimeError('pause requested')
            if (case/'prediction.jsonl').exists(): continue
            if case.exists():
                msg('no second attempt: ' + iid); continue
            if shutil.disk_usage(ROOT).free < 15 * 2**30: raise RuntimeError('low disk space')
            msg('starting '+iid)
            try:
                pred = solve(row, jobs)
            except Exception as exc:
                msg('no prediction '+iid+': '+str(exc))
                state = read(case/'status.json') if (case/'status.json').exists() else {}
                reason = state.get('reason')
                if reason in ('TimeoutError', 'model gate: TimeoutError', 'model gate: model stream failed', 'model gate: model stream ended before completion') and 'prompt_reserved_at' in state:
                    consecutive_timeouts += 1
                    if consecutive_timeouts >= 3:
                        raise RuntimeError('Stopped after three consecutive model transport failures/timeouts, no solver retry') from exc
                    if reason.startswith('model gate:'): wait_for_model(model)
                    continue
                consecutive_timeouts = 0
                if state.get('reason') not in ('empty patch', 'no completed ACP turn with an observed edit'):
                    raise RuntimeError('Stopped on infrastructure/transport failure, no solver retry') from exc
                continue
            consecutive_timeouts = 0
            assert pred['model_name_or_path'] == MODEL
            msg('frozen '+iid)
        save(ROOT/'solve.done', {'total': 300, 'time':time.time()})
        return
    while True:
        made_progress = False
        for row in rows:
            iid=row['instance_id']; predfile=jobs/iid/'prediction.jsonl'; out=verdicts/(iid+'.json'); blocked=ROOT/'grading'/iid/'blocked.json'
            if out.exists() or blocked.exists() or not predfile.exists(): continue
            if (ROOT/'PAUSE').exists(): return
            if shutil.disk_usage(ROOT).free < 15 * 2**30: raise RuntimeError('low disk space')
            pred=read(predfile); assert pred['model_name_or_path']==MODEL
            msg('grading '+iid)
            for n in range(2):
                try:
                    result=grade(row,pred,ROOT)
                except GradeError as exc:
                    msg(str(exc))
                    if n==0: time.sleep(20); continue
                    save(blocked, {'error':str(exc)}); raise
                else:
                    save(out,result); msg(result['status']+' '+iid); break
            made_progress=True
        if (ROOT/'solve.done').exists() and not made_progress:
            from swebench.harness.reporting import make_run_report
            os.chdir(ROOT)
            preds = {p.parent.name:read(p) for p in jobs.glob('*/prediction.jsonl')}
            assert preds
            run_id = 'aries-lite-test-' + hashlib.sha256(os.fsencode(ROOT)).hexdigest()[:16]
            summary=make_run_report(preds,rows,run_id,report_dir=ROOT/'results')
            msg('official report '+str(summary)); return
        if not made_progress: time.sleep(10)


if __name__=='__main__':
    os.umask(0o077)
    try:
        main(sys.argv[1])
    except BaseException:
        traceback.print_exc(); sys.exit(1)
