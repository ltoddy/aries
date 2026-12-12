"""Offline final release audit. Use the run/.submit-venv interpreter with -IB."""

import ast
from collections import Counter, defaultdict
from contextlib import redirect_stderr, redirect_stdout
import gzip
import hashlib
import io
import ipaddress
import json
import os
from pathlib import Path
import re
import runpy
import stat
import sys
import tempfile

BASE = Path(__file__).resolve().parent
RUN = BASE / 'run'
ROOT = RUN / 'submission/submission-repo'
REPORT = RUN / 'editorial/release-audit.json'
DATA_SHA = '438e281d80587aa7be470896ce410557002fde02d2ceee3e099331d308f62dd3'
TARGET = {'psf__requests-1963', 'psf__requests-2317'}
LEG = runpy.run_path(str(BASE / 'audit_release.py'))
SAFE = runpy.run_path(str(BASE / 'safe_trajs.py'))
MAP = re.compile(rb'''(?i)\bproxies[ \t]*=[ \t]*(\{[^\r\n{}]*\})''')
FIELD = re.compile(rb'''(?i)(['"])([\w.+:/-]+)\1[ \t]*:[ \t]*(['"])([^'"\r\n]*)\3''')
MASK = b'[REDACTED]'
IP = re.compile(r'(?<![\w.\-])(?:\d{1,3}\.){3}\d{1,3}(?![\w.\-])')
CONFIG = re.compile(r'''(?ix)\b(?:https?_proxy|all_proxy|no_proxy|socks_proxy|ftp_proxy|pip_(?:extra_)?index_url|npm_config_registry|uv_index_url|registry-mirrors)\b["']?\s*[:=]\s*(?:(["'])([^\r\n]*?)\1|([^\s,;)}]+))''')
PRIVATE = re.compile(r'(?i)(?:artifactory\.[\w.-]+|[\w.-]+\.(?:intranet|corp|lan|svc\.cluster\.local|bytedance\.(?:net|com)|byteintl\.net|byted\.org|ace-research\.openai\.org))\b')
HOSTPATH = re.compile(r'(?i)/(?:Users/[^/\s]+|private/(?:var|tmp)|var/folders|tmp/aries-[\w-]+|root/(?:\.ssh|\.aws|\.config)|mnt/(?:users|home)|workspace/[^/\s]+)|[A-Z]:[\\/]+Users[\\/]+[^\\/\s]+')
ABS = re.compile(r'''(?:^|(?<=[\s`"'=:(]))/([a-zA-Z][\w.-]{0,60})/''', re.M)
URI = re.compile(r'''file://(/[^\s'"<>]*)''')
STRONG = re.compile(r'(?i)(?:-----BEGIN [A-Z ]*PRIVATE KEY(?: BLOCK)?-----|\bAWS4-HMAC-SHA256\s+Credential=|\b(?:sk_live_|rk_live_|sk-ant-|AKIA|ASIA|ghp_|github_pat_|glpat-|xox[baprs]-|hf_)[A-Za-z0-9_-]{12,})')


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def digest(blob):
    return hashlib.sha256(blob).hexdigest()


def regular(p):
    require(p.resolve() == p and stat.S_ISREG(p.lstat().st_mode), 'unsafe_file')
    return p


def read(p):
    return regular(p).read_bytes()


def replace(p, data):
    regular(p)
    old = p.stat()
    require(old.st_nlink == 1, 'shared_write_target')
    with tempfile.NamedTemporaryFile(dir=p.parent, delete=False) as f:
        tmp = Path(f.name)
    try:
        tmp.write_bytes(data)
        os.chmod(tmp, stat.S_IMODE(old.st_mode))
        require(p.stat() == old, 'concurrent_change')
        os.replace(tmp, p)
    finally:
        tmp.unlink(missing_ok=True)


def unpack(p):
    with gzip.GzipFile(fileobj=io.BytesIO(read(p))) as f:
        b = f.read(128 * 1024**2 + 1)
    require(len(b) <= 128 * 1024**2, 'gzip_size')
    return b


def clean(raw):
    vals, counts = set(), Counter()
    def mapping(m):
        d = ast.literal_eval(m[1].decode('ascii'))
        require(isinstance(d, dict), 'proxy_syntax')
        fields = list(FIELD.finditer(m[1]))
        require(len(fields) == len(d), 'unsupported_proxy_field')
        start = m.start(1) - m.start()
        out = m[0]
        for k in reversed(fields):
            val = k[4]
            require(isinstance(d[k[2].decode()], str) and d[k[2].decode()].encode() == val, 'escaped_proxy')
            if val and val != MASK:
                vals.add(val)
                counts['bypass' if k[2].lower() in {b'no', b'no_proxy'} else 'other_proxy'] += 1
                out = out[:start + k.start(4)] + MASK + out[start + k.end(4):]
        return out
    new = MAP.sub(mapping, raw)
    require(all(v not in new for v in vals), 'same_value_outside_recognized_field')
    require(len(new.split(b'\n')) == len(raw.split(b'\n')), 'line_count_changed')
    changed = [n for n, (a,b) in enumerate(zip(raw.split(b'\n'), new.split(b'\n')), 1) if a != b]
    for n in changed:
        line = raw.split(b'\n')[n-1]
        require(re.match(rb'^\s*proxies\s*=', line) and not re.search(rb'\b(?:PASSED|FAILED|SKIPPED|ERROR|XFAIL)\b|::test_', line), 'grading_line')
    return new, counts, changed


def jsonload(b):
    return json.loads(b, object_pairs_hook=LEG['checked_object'])


def strings(o):
    if isinstance(o, str):
        yield o
    elif isinstance(o, dict):
        for k,v in o.items():
            yield k
            if isinstance(v, str) and re.fullmatch(LEG['SECRET_KEY'], k, re.I):
                yield k + '=' + json.dumps(v)
            yield from strings(v)
    elif isinstance(o, list):
        for v in o:
            yield from strings(v)


class Scan:
    def __init__(self):
        self.count = Counter()
        self.findings = defaultdict(Counter)

    def check(self, p, text, iid):
        counts = self.count
        def flag(tag, n=1):
            self.findings[str(p.relative_to(ROOT))][tag] += n
        family = iid.partition('__')[0]
        for line in text.split('\n'):
            if not line:
                continue
            lower = line.lower()
            h = Counter()
            LEG['content'](line, h)
            counts.update(h)
            for k, n in h.items():
                if k == 'review.secret_assignment' and iid == 'pytest-dev__pytest-11148' and len(re.findall(r'<\w+\.\w*Token:\s*\w+>', line, re.I)) == n:
                    counts['accepted.enum_sentinel'] += n
                elif k == 'review.authorization_shape' and family == 'psf' and h['evidence.basic_demo_pair'] == n:
                    counts['accepted.basic_demo'] += n
                elif k == 'hold.url_credential_shape' and iid == 'psf__requests-3362' and h['evidence.pytest_reserved_domain_query'] == n:
                    counts['accepted.test_url_query'] += n
                elif k.startswith('hold.') or k in ('review.secret_assignment','review.authorization_shape','review.model_or_configured_endpoint'):
                    flag(k,n)
                elif k == 'review.internal_hostname':
                    if (iid in {'pylint-dev__pylint-7114','pylint-dev__pylint-7228'} and re.fullmatch(r'diff --git a/(doc/whatsnew/fragments/\d+\.internal(?:\.\w+)?) b/\1',line)) or (iid in {'pallets__flask-4045','psf__requests-3362'} and all(m[0].lower().endswith('localhost.localdomain') for m in LEG['INTERNAL'].finditer(line))):
                        counts['accepted.loopback_fixture_or_news_filename'] += n
                    else:
                        flag(k,n)
                elif k == 'review.path_home':
                    if family == 'pytest-dev' and ('::test' in line or re.search(r'''['"]/home/user/''',line)):
                        counts['accepted.home_test_input'] += n
                    else:
                        flag(k,n)
                elif k == 'review.path_unix_temp':
                    for m in re.finditer(r'/(?:private/)?(?:tmp|var/tmp)/([^/\s\'"<>]*)', line):
                        if not m[1].startswith(('pytest-', 'tmp', 'pip-')) and not (iid=='pytest-dev__pytest-11143' and '::test' in line):
                            flag('other_temp')
                elif k == 'review.path_root_home' and family=='sphinx-doc' and all(re.search(r'/tmp/pytest-[^\s\x27\x22<>]+$',line[:m.start()]) for m in re.finditer(r'/root/',line)):
                    counts['accepted.nested_sphinx_test_root'] += n
                elif k in {'review.path_solver_temp','review.path_mac_temp','review.path_root_home'}:
                    flag(k,n)
            if h.get('review.local_or_internal_endpoint') or h.get('review.other_endpoint'):
                for m in LEG['URL'].finditer(line):
                    host = m[1].lower().rsplit('@',1)[-1].split(':')[0].rstrip('.,);')
                    if LEG['suffix'](host, LEG['PUBLIC'] + ('pypa.io','pythonhosted.org','example.com','example.net','example.org','test','invalid','httpbin.org','google.co.uk','localhost','localdomain')) or host == '127.0.0.1':
                        continue
                    hid = digest(host.encode())[:8]
                    if (iid=='psf__requests-3362' and hid in {'cfae0d42','20030756','a228a5d4','507b8151'} and ('::test' in line or 'test_' in line or 'assert ' in line)) or (family=='scikit-learn' and hid=='40eab8f7' and 'see' in lower and 'ssl' in lower):
                        counts['accepted.test_or_doc_endpoint'] += 1
                    else:
                        flag('unreviewed_endpoint')
            if STRONG.search(line):
                flag('strong_credential')
            if HOSTPATH.search(line):
                if re.fullmatch(r'diff --git a/(doc/users/[^\s]+) b/\1',line) and all(line[:m.start()].endswith(('a/doc','b/doc')) for m in HOSTPATH.finditer(line)):
                    counts['accepted.relative_doc_users_diff_header'] += 1
                else:
                    flag('host_path')
            if PRIVATE.search(line):
                flag('private_registry_or_domain')
            if 'proxy' in lower or 'registry' in lower or 'index' in lower:
                for m in CONFIG.finditer(line):
                    v = m[2] if m[1] else m[3]
                    if v and v != MASK.decode():
                        flag('explicit_network_setting')
            if 'proxies' in lower and '=' in line:
                for m in MAP.finditer(line.encode()):
                    if any(v and v!=MASK.decode() for v in ast.literal_eval(m[1].decode()).values()):
                        flag('unredacted_proxy_value')
            if '.' in line:
                for m in IP.finditer(line):
                    try:
                        addr = ipaddress.IPv4Address(m[0])
                    except ValueError:
                        counts['ignored.non_ipv4_numeric'] += 1
                        continue
                    if addr.is_private and not (addr.is_loopback or addr.is_unspecified):
                        flag('private_network_address')
            if '/' in line:
                for m in ABS.finditer(line):
                    root = m[1]
                    if root in {'opt','testbed','tmp','usr','etc','home'}:
                        counts['absolute.known_root'] += 1
                    elif (family in {'psf','pallets'} and m.start() and line[m.start()-1] in "\"'") or (family=='pytest-dev' and '::test' in line) or (family=='django' and 'locale' in lower and line.startswith('+ ')):
                        counts['absolute.test_route_or_shell_expression'] += 1
                    else:
                        flag('other_absolute_root')
                for m in URI.finditer(line):
                    if m[1] == '/etc/xml/catalog':
                        counts['accepted.system_xml_catalog'] += 1
                    elif m[1].startswith(('/testbed','/opt/')) or m[1]=='/':
                        counts['file_uri.container_or_placeholder'] += 1
                    else:
                        flag('other_file_uri')


def execute(report):
    os.environ.update(HF_HUB_OFFLINE='1', HF_DATASETS_OFFLINE='1', HF_HUB_DISABLE_TELEMETRY='1', PYTHON_DOTENV_DISABLED='1')
    import pyarrow.parquet as pq
    from swebench.submit.package import _grade
    basefiles = list((RUN/'results').glob('*.json'))
    require(len(basefiles)==1, 'baseline_count')
    baseline = jsonload(read(basefiles[0]))
    ids = set(baseline['submitted_ids'])
    expect = set(baseline['resolved_ids'])
    require(len(ids)==len(baseline['submitted_ids'])==274 and ids==set(baseline['completed_ids']) and expect<=ids and all(LEG['IID'].fullmatch(i) for i in ids), 'baseline_coverage')
    dataset = regular(RUN/'test.parquet')
    require(digest(read(dataset)) == DATA_SHA, 'parquet_hash')
    columns = 'instance_id repo version base_commit environment_setup_commit image eval_type eval_script log_parser FAIL_TO_PASS PASS_TO_PASS'.split()
    table = pq.read_table(dataset, columns=columns).to_pylist()
    instances = {r['instance_id']:r for r in table}
    require(len(table)==len(instances)==300 and ids<=instances.keys(), 'dataset_coverage')
    report['inputs']={'expected_instances':274,'dataset_rows':300,'test_parquet_sha256':DATA_SHA,'original_results_sha256':digest(read(basefiles[0]))}
    expected = {'all_preds.jsonl'} | {f'trajs/{i}.jsonl' for i in ids} | {f'logs/{i}/{n}' for i in ids for n in ('patch.diff','report.json','test_output.txt.gz')}
    dirs = {'logs','trajs'} | {'logs/'+i for i in ids}
    require(ROOT.resolve()==ROOT, 'unsafe_root')
    snapshot = {}
    seen_dirs=set()
    for base, ds, fs in os.walk(ROOT, followlinks=False, onerror=lambda _:require(False,'walk_error')):
        for d in ds:
            x=Path(base)/d
            require(not x.is_symlink(), 'directory_link')
            seen_dirs.add(str(x.relative_to(ROOT)))
        for n in fs:
            x=regular(Path(base)/n)
            require(x.stat().st_size<=100*1024**2,'oversize_file')
            snapshot[str(x.relative_to(ROOT))]=digest(read(x))
    require(set(snapshot)==expected and seen_dirs==dirs, 'artifact_allowlist')
    preds={}
    for l in read(ROOT/'all_preds.jsonl').splitlines():
        p=jsonload(l); i=p['instance_id']; require(i in ids and i not in preds and set(p)=={'instance_id','model_patch','model_name_or_path'} and p==jsonload(read(RUN/'attempts'/i/'prediction.jsonl')), 'prediction_mismatch'); preds[i]=p
    require(preds.keys()==ids, 'prediction_coverage')
    stats=Counter()
    with SAFE['directory'](BASE) as b, SAFE['directory']('run',b) as r:
        public=SAFE['collect'](r,stats)
    for i in ids:
        n=i+'.jsonl'
        require(read(ROOT/'trajs'/n)==read(RUN/'public-trajs'/n)==public[n], 'trajectory_not_verified')
        require(read(ROOT/'logs'/i/'patch.diff')==preds[i]['model_patch'].encode(), 'patch_mismatch')
    artifacts=report['final_artifacts']={'allowlist_files':len(expected),'hidden_or_unexpected_files':0,'over_100_MiB':0,'verified_trajectories':274,'trajectories_replaced':0,'tool_notifications':stats['tool_call']+stats['tool_call_update'],'verified_predictions':274,'proxy_log_copies_modified_this_run':0,'redactions':{},'files_privacy_checked':0}
    edits={}
    for i in sorted(TARGET):
        source=list((RUN/'logs/run_evaluation').glob('*/*/'+i+'/test_output.txt'))
        require(len(source)==1,'proxy_log_source_count')
        original=read(source[0]); sanitized, counts, rows=clean(original)
        require(counts and rows and clean(sanitized)[0]==sanitized,'redaction_evidence')
        p=ROOT/'logs'/i/'test_output.txt.gz';current=unpack(p)
        require(current in (original,sanitized),'not_an_original_or_verified_projection')
        edits[i]=(p,current!=sanitized,sanitized)
        artifacts['redactions'][i]={'fields':dict(counts),'changed_line_numbers':rows,'grading_lines_changed':0}
    for i,(p,needs,cleaned) in edits.items():
        if needs:
            replace(p,gzip.compress(cleaned,mtime=0)); artifacts['proxy_log_copies_modified_this_run']+=1
        require(unpack(p)==cleaned,'redaction_roundtrip')
    artifacts['proxy_log_copies_sanitized'] = len(edits)
    artifacts['proxy_fields_redacted'] = sum(sum(r['fields'].values()) for r in artifacts['redactions'].values())
    baseline_logs = {p.parent.name: p.parent for p in (RUN/'logs/run_evaluation').glob('*/*/*/test_output.txt') if p.parent.name in ids}
    require(baseline_logs.keys()==ids, 'source_log_coverage')
    scan=Scan(); resolved=set(); errors={}; n_grade=0; total=0
    with tempfile.TemporaryDirectory(prefix='swe-final-grade-') as tmp:
        log=Path(tmp)/'test_output.txt'
        for i in sorted(ids):
            base=ROOT/'logs'/i
            raw=unpack(base/'test_output.txt.gz'); total+=len(raw)
            source = baseline_logs[i]
            require(raw == (edits[i][2] if i in edits else read(source/'test_output.txt')), 'unexpected_log_difference')
            require(read(base/'report.json')==read(source/'report.json') and read(base/'patch.diff')==read(source/'patch.diff'), 'unexpected_scoring_artifact_difference')
            log.write_bytes(raw)
            try:
                with redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO()):
                    verdict=_grade(instances[i],base/'patch.diff',log,preds[i]['model_name_or_path'])
                require(type(verdict) is bool,'grade_type'); n_grade+=1
                if verdict: resolved.add(i)
            except Exception as exc:
                errors[i]=type(exc).__name__
            scan.check(base/'test_output.txt.gz',raw.decode(),i)
            scan.check(base/'patch.diff',preds[i]['model_patch'],i)
            for p,o in [(base/'report.json',jsonload(read(base/'report.json'))),(ROOT/'all_preds.jsonl',preds[i])]:
                for s in strings(o): scan.check(p,s,i)
            scan.check(ROOT/'trajs'/(i+'.jsonl'),public[i+'.jsonl'].decode(),i)
    changed=[]; hashed=hashlib.sha256()
    for name in sorted(expected):
        h=digest(read(ROOT/name)); hashed.update(f'{name}\0{h}\n'.encode())
        if h!=snapshot[name]: changed.append(name)
    require(set(changed)<={f'logs/{i}/test_output.txt.gz' for i in TARGET},'other_artifact_changed')
    current_names = {str(p.relative_to(ROOT)) for p in ROOT.rglob('*') if not p.is_dir() or p.is_symlink()}
    require(current_names==expected,'final_inventory_changed')
    artifacts['unchanged_original_test_logs_in_final'] = len(ids)-len(edits)
    artifacts['release_scope'] = 'submission-repo only; not entry or local submission.json'
    artifacts.update(files_privacy_checked=len(expected),decoded_test_output_bytes=total,changed_files=changed,manifest_sha256=hashed.hexdigest(),privacy_counts=dict(scan.count),privacy_findings=dict(scan.findings))
    entry = set(jsonload(read(RUN/'submission/entry/results/results.json'))['resolved'])
    report['grading']={'method':'swebench.submit.package._grade','final_gzip_logs_regraded':n_grade,'errors':errors,'baseline_resolved':len(expect),'final_resolved':len(resolved),'final_unresolved':n_grade-len(resolved),'resolved_ids_compared':not errors and n_grade==274,'resolved_sets_equal':not errors and n_grade==274 and expect==resolved,'unexpectedly_resolved':sorted(resolved-expect),'unexpectedly_unresolved':sorted(expect-resolved-errors.keys()),'entry_resolved_equal':not errors and resolved==entry}
    if scan.findings: report['blockers'].append('unresolved_privacy_findings')
    if errors or n_grade!=274 or expect!=resolved or resolved!=entry: report['blockers'].append('grading_or_resolved_set_mismatch')


def main():
    report={'target':'run/submission/submission-repo','status':'BLOCKED','release_approved':False,'blockers':[],'grading':{'final_gzip_logs_regraded':0,'resolved_sets_equal':None},'uploaded':False,'git_commit_created':False,'original_outputs_modified':False}
    try:
        execute(report)
    except Exception as exc:
        report['blockers'].append('audit_incomplete:'+type(exc).__name__)
        if isinstance(exc,ValueError) and exc.args and re.fullmatch('[a-z_]{3,55}',str(exc.args[0])):
            report['blockers'].append(exc.args[0])
    if not report['blockers']:
        report.update(status='PASS',release_approved=True)
    replace(REPORT,(json.dumps(report,indent=2,sort_keys=True)+'\n').encode())
    print(json.dumps({k:report[k] for k in ('status','blockers','grading')},sort_keys=True))
    return 2 if report['blockers'] else 0


if __name__=='__main__':
    sys.exit(main())
