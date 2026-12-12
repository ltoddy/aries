"""Offline SWE-Lite release audit. Run with python3 -IB. JSON goes only to stdout.

Default: compare inputs, staging and run/submission. --package checks just an
explicit submission root against the expected instance count. --details includes
per-file counts; unknown path components are opaque, never record text. Exit
2 means hold (findings, missing package, incomplete inspection or inventory).
A zero exit is a pattern check, not proof of absence or permission to publish.
"""

import argparse
import base64
import binascii
from collections import Counter, defaultdict
from contextlib import contextmanager, nullcontext
import gzip
import hashlib
import ipaddress
import json
import os
from pathlib import Path
import re
import stat
import sys
import zlib

BASE = Path(__file__).resolve().parent
REPO = BASE.parents[1]
RUN = BASE / 'run'
MIB = 1024 * 1024
IID = re.compile(r'(?:astropy__astropy|django__django|matplotlib__matplotlib|mwaskom__seaborn|pallets__flask|psf__requests|pydata__xarray|pylint-dev__pylint|pytest-dev__pytest|scikit-learn__scikit-learn|sphinx-doc__sphinx|sympy__sympy)-[0-9]{1,7}')
TOOLS = set('Read Grep Glob Edit MultiEdit Write Bash'.split())
EVENTS = set('agent_message_chunk agent_thought_chunk user_message_chunk tool_call tool_call_update'.split())
FIELDS = set('rawInput rawOutput content text toolCallId name title time kind status sessionUpdate file_path path base_dir pattern offset limit full_path hidden respect_ignore old_text new_text edits files matches truncated diff original_content model_patch model_name_or_path instance_id'.split())
RESULTS = {'results.json', 'resolved_by_repo.json', 'resolved_by_time.json'}
LOGS = {'patch.diff', 'report.json', 'test_output.txt', 'test_output.txt.gz'}
LOCAL_LOGS = {'eval.sh', 'run_instance.log'}
SAFE_PARTS = RESULTS | LOGS | LOCAL_LOGS | set('scripts swe-lite-test-run run attempts staging-trajs all_preds.jsonl prediction.jsonl trajectory.jsonl status.json logs run_evaluation run.json results submission submission-repo entry trajs metadata.yaml README.md submission.json target debug release deps incremental build .gitignore .submit-venv .uv-cache .git objects pack lib site-packages bin upstream-cli'.split())
CRED_DIRS = {'.ssh', '.gnupg', '.aws', '.azure', '.kube', '.docker', '.config', '.git-credentials', '.password-store', 'keychains'}
TOKEN = re.compile(r'(?<![A-Za-z0-9])(?:sk-(?:[\w-]{12,})|(?:gh[pousr]_|github_pat_|glpat-|hf_|xox[baprs]-|npm_|pypi-)[\w.-]{12,}|(?:AKIA|ASIA)[A-Z0-9]{16}|AIza[\w-]{30,}|eyJ[\w-]{8,}\.[\w-]{8,}\.[\w-]{8,})')
PEM = re.compile(r'-----BEGIN (?:[A-Z0-9 ]+ )?PRIVATE KEY(?: BLOCK)?-----')
SECRET_KEY = r'(?:[\w-]*(?:api[_-]?key|access[_-]?(?:key|token)|auth[_-]?token|secret(?:[_-]?(?:key|access[_-]?key))?|client[_-]?secret|password|passwd|token))'
ASSIGN = re.compile(r'''(?ix)\b''' + SECRET_KEY + r'''["']?[ \t]*[:=][ \t]*(?:[rub]{0,2}(["'])([^\r\n]{1,256}?)\1|([^\s,;'"}\])]{1,256}))''')
AUTH = re.compile(r'(?i)\b(?:bearer|basic)\s+([A-Za-z0-9._~+/=-]{4,})')
PLACE = re.compile(r'(?i)(?:x+|\*+|\.+|<[^>]+>|\$\{?\w+\}?|redacted|example|dummy|fake|changeme|test(?:-?(?:key|token|secret|password))?|password|your[_-](?:api[_-]?)?(?:key|token)|not[-_ ]?secret)')
REFERENCE = re.compile(r'(?i)(?:none|null|true|false|self\..+|os\.(?:environ|getenv).+|settings\..+|request\..+|kwargs\..+)')
URL = re.compile(r'(?i)\b(?:https?|wss?|ftp|ssh|postgres(?:ql)?|mysql|redis)://([^\s/\'"`<>?#\\]+)([^\s\'"`<>\\]*)')
PUBLIC = ('github.com', 'githubusercontent.com', 'python.org', 'readthedocs.io', 'readthedocs.org', 'djangoproject.com', 'pypi.org', 'sphinx-doc.org', 'sympy.org', 'numpy.org', 'scipy.org', 'matplotlib.org', 'pytest.org', 'scikit-learn.org', 'w3.org', 'doi.org', 'stackoverflow.com')
LOCALHOST = re.compile(r'(?i)(?<![\w.])(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\])(?::\d+)?\b')
INTERNAL = re.compile(r'(?i)\b(?:[\w-]+\.)+(?:internal|intranet|corp|localdomain|bytedance\.(?:net|com)|byteintl\.net)\b')
PATHS = re.compile(r'(?P<home>/(?:Users|home)/[^/\s]+|[a-zA-Z]:[\\/]+Users[\\/]+[^\\/\s]+)|(?P<mac_temp>/(?:private/)?var/folders/)|(?P<solver_temp>/(?:private/)?tmp/aries-[\w-]+)|(?P<unix_temp>/(?:private/)?(?:tmp|var/tmp)/)|(?P<root_home>/root/)|(?P<container>/(?:testbed|opt/(?:miniconda3|conda))(?:/|\b))')
THOUGHT = re.compile(r'(?i)<(?:think|thinking|analysis|reasoning)>|<\|channel\|>analysis')
THOUGHT_KEYS = {'analysis', 'thinking', 'thought', 'reasoning', 'reasoning_content', 'encrypted_content'}


def ref(path):
    def part(s):
        if s in SAFE_PARTS or IID.fullmatch(s.removesuffix('.jsonl')):
            return s
        return '~' + hashlib.sha256(os.fsencode(s)).hexdigest()[:12]
    return '/'.join(map(part, path.parts)) or '.'


def emit(obj):
    print(json.dumps(obj, sort_keys=True, ensure_ascii=True))


@contextmanager
def opened(p, root=REPO):
    """Open only regular files, without following links in any path component."""
    flags = os.O_RDONLY | os.O_NOFOLLOW
    parts = p.relative_to(root).parts
    fd = os.open(root, flags | os.O_DIRECTORY)
    try:
        for s in parts[:-1]:
            nxt = os.open(s, flags | os.O_DIRECTORY, dir_fd=fd)
            os.close(fd)
            fd = nxt
        f = os.open(p.name, flags | os.O_NONBLOCK, dir_fd=fd)
    finally:
        os.close(fd)
    with os.fdopen(f, 'rb') as stream:
        st = os.fstat(f)
        if not stat.S_ISREG(st.st_mode):
            raise ValueError('not regular')
        yield stream
        end = os.fstat(f)
        if (end.st_size, end.st_mtime_ns) != (st.st_size, st.st_mtime_ns):
            raise ValueError('changed')


def suffix(host, roots):
    return any(host == k or host.endswith('.' + k) for k in roots)


def checked_object(pairs):
    obj = dict(pairs)
    if len(obj) != len(pairs):
        raise ValueError('duplicate field')
    return obj


def content(s, hits):
    low = s.lower()
    if any(k in low for k in ('sk-', 'ghp_', 'github_', 'gho_', 'ghu_', 'ghs_', 'ghr_', 'glpat-', 'hf_', 'xox', 'npm_', 'pypi-', 'akia', 'asia', 'aiza', 'eyj')):
        for _ in TOKEN.finditer(s):
            hits['hold.provider_token_shape'] += 1
    if 'private key' in low:
        for _ in PEM.finditer(s):
            hits['hold.private_key_header'] += 1
    if any(k in low for k in ('key', 'secret', 'token', 'password', 'passwd')):
        for m in ASSIGN.finditer(s):
            val = m[2] or m[3]
            if PLACE.fullmatch(val):
                k = 'fixture.placeholder_assignment'
            elif not m[1] and REFERENCE.fullmatch(val):
                k = 'reference.assignment'
            else:
                k = 'review.secret_assignment'
            hits[k] += 1
    if 'bearer' in low or 'basic' in low:
        for m in AUTH.finditer(s):
            header = re.search(r'''(?i)authorization["'\s:=]+$''', s[max(0, m.start()-32):m.start()])
            if m[0].lower().startswith('basic'):
                try:
                    decoded = base64.b64decode(m[1], validate=True)
                except (ValueError, binascii.Error):
                    decoded = b''
                if b':' not in decoded and not header:
                    continue
                demo = {b'user', b'pass', b'password', b'passwd', b'username', b'foo', b'bar', b'baz', b'hello', b'world', b'admin', b'test', b'testuser', b'testpass', b''}
                if b':' in decoded and all(v in demo for v in decoded.split(b':', 1)):
                    hits['evidence.basic_demo_pair'] += 1
            hits['fixture.placeholder_auth' if PLACE.fullmatch(m[1]) else 'review.authorization_shape'] += 1
    if '://' in s:
        for m in URL.finditer(s):
            authority = m[1].lower().rstrip('.,);')
            host = authority.rsplit('@', 1)[-1].split(']')[0].lstrip('[') if '[' in authority else authority.rsplit('@', 1)[-1].split(':')[0]
            if suffix(host, ('example.org', 'example.net', 'example.com', 'test', 'invalid', 'example')):
                k = 'fixture.reserved_domain'
            elif host == 'localhost' or INTERNAL.search(host):
                k = 'review.local_or_internal_endpoint'
            elif suffix(host, PUBLIC):
                k = 'info.public_host'
            else:
                try:
                    private = ipaddress.ip_address(host).is_private
                except ValueError:
                    private = False
                k = 'review.local_or_internal_endpoint' if private else 'review.other_endpoint'
            hits[k] += 1
            params = re.findall(r'(?i)[?&][\w.-]*(?:key|token|password|signature|secret)=([^&\s\]]*)', m[2])
            if '@' in authority or params:
                demo = ('@' not in authority and k == 'fixture.reserved_domain' and '::test' in s and '[' in s and
                        all(v in {'value', 'test', 'foo', 'bar', 'xxx'} for v in params))
                hits['fixture.pytest_demo_query' if demo else 'hold.url_credential_shape'] += 1
                if k == 'fixture.reserved_domain' and '::test' in s and '[' in s:
                    hits['evidence.pytest_reserved_domain_query'] += 1
            if re.search(r'(?i)/(?:v\d+/)?(?:chat/completions|responses|embeddings)\b', m[2]) or 'base_url' in low[max(0, m.start()-30):m.start()] or 'base-url' in low[max(0, m.start()-30):m.start()]:
                hits['review.model_or_configured_endpoint'] += 1
    if 'localhost' in low or '127.' in s or '0.0.0.0' in s or '::1' in s:
        for _ in LOCALHOST.finditer(s):
            hits['review.loopback_or_bind_address'] += 1
    if any(x in low for x in ('internal', 'intranet', 'corp', 'localdomain', 'bytedance', 'byteintl')):
        for _ in INTERNAL.finditer(s):
            hits['review.internal_hostname'] += 1
    if any(x in low for x in ('/users/', '/home/', 'users\\', '/var/', '/tmp/', '/root/', '/testbed', '/opt/')):
        for m in PATHS.finditer(s):
            hits[('info.' if m.lastgroup == 'container' else 'review.') + 'path_' + m.lastgroup] += 1
    if '<' in s:
        for _ in THOUGHT.finditer(s):
            hits['hold.private_text_marker'] += 1


class Audit:
    def __init__(self, details):
        self.details = details
        self.totals = defaultdict(Counter)
        self.affected = defaultdict(Counter)
        self.scope = Counter()
        self.problems = Counter()
        self.inventory = Counter()
        self.large = []
        self.ids = defaultdict(set)
        self.digests = defaultdict(dict)
        self.package = RUN / 'submission'

    def label(self, p):
        if p.is_relative_to(self.package):
            return 'package/' + ref(p.relative_to(self.package))
        return ref(p.relative_to(REPO))

    def problem(self, kind, p=None):
        self.problems[kind] += 1
        if self.details and p is not None:
            emit({'path': self.label(p), 'issue': kind})

    def visit(self, obj, h):
        if isinstance(obj, dict):
            for k, v in obj.items():
                if k.lower() in THOUGHT_KEYS:
                    h['hold.private_field'] += 1
                if isinstance(v, str) and re.fullmatch(SECRET_KEY, k, re.I):
                    content(k + '=' + json.dumps(v), h)
                self.visit(k, h)
                self.visit(v, h)
        elif isinstance(obj, list):
            for v in obj:
                self.visit(v, h)
        elif isinstance(obj, str):
            content(obj, h)

    def trajectory(self, o, h, text):
        label = o.get('sessionUpdate')
        label = label if isinstance(label, str) and label in EVENTS else 'other'
        h['event.' + label] += 1
        if label == 'agent_thought_chunk':
            h['hold.private_event'] += 1
        if label == 'agent_message_chunk' and isinstance(o.get('text'), str):
            text.append(o['text'])
        name = o.get('name')
        if label == 'tool_call':
            h['tool.' + (name if isinstance(name, str) and name in TOOLS else 'other')] += 1
        safe = ((label == 'tool_call' and set(o) == {'sessionUpdate', 'name'} and isinstance(name, str) and name in TOOLS) or
                (label == 'tool_call_update' and set(o) == {'sessionUpdate', 'status'} and o['status'] in ('completed', 'failed', 'pending', 'in_progress')))
        if not safe:
            h['hold.raw_trajectory_record'] += 1
        for k, v in o.items():
            group = k if k in FIELDS else 'other'
            h['field.' + group] += 1
            if k in ('rawInput', 'rawOutput') and isinstance(v, dict):
                for f in v:
                    h['field.' + k + '.' + (f if f in FIELDS else 'other')] += 1
            if k == 'text' and label == 'agent_message_chunk':
                continue
            sub = Counter()
            self.visit({k: v}, sub)
            h.update(sub)
            if self.details:
                h.update({'at.' + group + '.' + key: n for key, n in sub.items()})

    def scan(self, p, group, kind, iid=None):
        h = Counter()
        text = []
        digest = hashlib.sha256()
        rows = size = 0
        try:
            with opened(p, REPO if p.is_relative_to(REPO) else self.package) as src:
                compressed = p.suffix == '.gz'
                with (gzip.GzipFile(fileobj=src) if compressed else nullcontext(src)) as f:
                    if kind == 'json':
                        data = f.read(32 * MIB + 1)
                        if len(data) > 32 * MIB:
                            raise ValueError('limit')
                        self.visit(json.loads(data, object_pairs_hook=checked_object), h)
                        size = len(data)
                    else:
                        while line := f.readline(8 * MIB + 1):
                            size += len(line)
                            if len(line) > 8 * MIB or size > 512 * MIB or (kind == 'trajectory' and size > 32 * MIB):
                                raise ValueError('limit')
                            s = line.decode('utf-8')
                            if kind == 'text' and '\x00' in s:
                                h['review.nul_in_text'] += s.count('\x00')
                                s = s.replace('\x00', '')
                            if kind == 'text':
                                content(s, h)
                                continue
                            o = json.loads(s, object_pairs_hook=checked_object)
                            if not isinstance(o, dict):
                                raise ValueError('shape')
                            rows += 1
                            if kind == 'trajectory':
                                digest.update(line)
                                self.trajectory(o, h, text)
                            else:
                                identity = o.get('instance_id')
                                if not isinstance(identity, str) or not IID.fullmatch(identity) or (iid and iid != identity) or identity in self.ids[group]:
                                    raise ValueError('identity')
                                if set(o) != {'instance_id', 'model_name_or_path', 'model_patch'} or not isinstance(o['model_patch'], str) or not o['model_patch'].strip():
                                    self.problem('unexpected_prediction_schema', p)
                                self.ids[group].add(identity)
                                self.digests[group][identity] = hashlib.sha256(json.dumps(o, sort_keys=True).encode()).digest()
                                self.visit(o, h)
            if kind in ('prediction', 'trajectory') and not rows:
                raise ValueError('empty')
            if kind == 'trajectory':
                self.digests[group][iid] = digest.digest()
                self.ids[group].add(iid)
                content(''.join(text), h)
            self.scope[group + '.files'] += 1
            self.scope[group + '.decoded_bytes'] += size
            if rows:
                self.scope[group + '.records'] += rows
        except (OSError, EOFError, ValueError, RecursionError, zlib.error):
            self.problem('unreadable_invalid_changed_or_limit:' + group, p)
        self.totals[group].update(h)
        self.affected[group].update(h.keys())
        if self.details and h:
            emit({'path': self.label(p), 'group': group, 'counts': h})

    def walk(self, root, package=False):
        for base, dirs, files in os.walk(root, followlinks=False, onerror=lambda _: self.problem('walk_error', root)):
            base = Path(base)
            for d in sorted(dirs):
                p = base / d
                if p.is_symlink() or d.lower() in CRED_DIRS or d == '.git' or (package and d.startswith('.')):
                    dirs.remove(d)
                    if package:
                        self.problem('excluded_package_directory_or_link', p)
                    else:
                        self.inventory['pruned_dir_or_link'] += 1
            dirs.sort()
            for f in sorted(files):
                yield base / f

    def repo_inventory(self):
        rules = []
        for root in (REPO, BASE):
            with opened(root / '.gitignore') as f:
                for rule in f.read().decode().splitlines():
                    if re.fullmatch(r'[\w.-]+/', rule):
                        rules.append((root, rule[:-1]))
        for p in self.walk(REPO):
            try:
                st = p.lstat()
            except OSError:
                self.problem('inventory_stat_error')
                continue
            if not stat.S_ISREG(st.st_mode):
                self.inventory['link_or_special'] += 1
                continue
            hidden = any(s.startswith('.') for s in p.relative_to(REPO).parts)
            self.inventory['regular'] += 1
            self.inventory['hidden_regular'] += hidden
            if st.st_size > 100 * MIB:
                ignored = any(p.is_relative_to(d) and s in p.relative_to(d).parts[:-1] for d, s in rules)
                self.large.append({'path': self.label(p), 'bytes': st.st_size, 'hidden': hidden, 'matches_simple_directory_ignore': ignored})
        self.large.sort(key=lambda x: x['path'])

    def check_set(self, label, got, wanted):
        for k, s in (('missing', wanted - got), ('extra', got - wanted)):
            if s:
                self.problems[label + '.' + k] += len(s)
                if self.details:
                    emit({'issue': label + '.' + k, 'instances': sorted(s)})

    def inputs(self):
        candidates = set()
        for d in sorted((RUN / 'attempts').iterdir()):
            pred = d / 'prediction.jsonl'
            if d.is_symlink() or not IID.fullmatch(d.name):
                self.problem('unexpected_attempt_folder', d)
                continue
            present = os.path.lexists(pred)
            with opened(d / 'status.json') as f:
                completed = json.load(f).get('status') == 'completed'
            if present != completed:
                self.problem('prediction_status_mismatch', d)
            if not present:
                self.scope['attempt.without_prediction'] += 1
                continue
            candidates.add(d.name)
            self.scan(pred, 'attempt.prediction', 'prediction', d.name)
            self.scan(d / 'trajectory.jsonl', 'attempt.trajectory', 'trajectory', d.name)
        self.scan(RUN / 'all_preds.jsonl', 'staging.prediction', 'prediction')
        for p in sorted((RUN / 'staging-trajs').iterdir()) if (RUN / 'staging-trajs').is_dir() else ():
            if IID.fullmatch(p.stem) and p.suffix == '.jsonl':
                self.scan(p, 'staging.trajectory', 'trajectory', p.stem)
            else:
                self.problem('unexpected_staged_file', p)
        for g in ('trajectory', 'prediction'):
            self.check_set('staging.' + g, self.ids['staging.' + g], candidates)
            a, b = (self.digests[x + '.' + g] for x in ('attempt', 'staging'))
            for i in a.keys() & b.keys():
                if a[i] != b[i]:
                    self.problem('staged_content_mismatch:' + g)
        logs = RUN / 'logs/run_evaluation'
        for p in self.walk(logs):
            parts = p.relative_to(logs).parts
            if len(parts) == 2 and p.name == 'run.json':
                self.scan(p, 'eval.run.json', 'json')
            elif len(parts) == 4 and parts[2] in candidates and p.name in LOGS | LOCAL_LOGS:
                key = 'eval.' + p.name
                if parts[2] in self.ids[key]:
                    self.problem('duplicate_candidate_log:' + key, p)
                self.ids[key].add(parts[2])
                self.scan(p, key, 'json' if p.suffix == '.json' else 'text')
            else:
                self.problem('out_of_scope_eval_member', p)
        for name in ('patch.diff', 'report.json', 'test_output.txt'):
            ids = self.ids['eval.' + name].copy()
            if name == 'test_output.txt':
                ids.update(self.ids['eval.test_output.txt.gz'])
            self.check_set('eval.' + name, ids, candidates)
        return candidates

    def release(self, candidates, without_trajs=False):
        pkg = self.package
        if not pkg.is_dir() or pkg.is_symlink():
            self.problem('no_package_or_link')
            return
        for p in self.walk(pkg, package=True):
            parts = p.relative_to(pkg).parts
            name = p.name
            st = p.lstat()
            if st.st_size > 100 * MIB:
                self.problem('oversize_package_file', p)
            if not stat.S_ISREG(st.st_mode):
                self.problem('package_link_or_special', p)
            elif parts == ('submission-repo', 'all_preds.jsonl'):
                self.scan(p, 'package.prediction', 'prediction')
            elif len(parts) == 3 and parts[:2] == ('submission-repo', 'trajs') and IID.fullmatch(p.stem) and p.suffix == '.jsonl':
                self.scan(p, 'package.trajectory', 'trajectory', p.stem)
            elif len(parts) == 4 and parts[:2] == ('submission-repo', 'logs') and IID.fullmatch(parts[2]) and name in LOGS:
                self.ids['package.' + name].add(parts[2])
                self.scan(p, 'package.' + name, 'json' if name == 'report.json' else 'text')
            elif parts in (('entry', 'metadata.yaml'), ('entry', 'README.md'), ('submission.json',)) or (len(parts) == 3 and parts[:2] == ('entry', 'results') and name in RESULTS):
                self.scan(p, ('wrapper.' if len(parts) == 1 else 'entry.') + name, 'json' if p.suffix == '.json' else 'text')
            else:
                self.problem('unexpected_package_member_not_opened', p)
        want = self.ids['package.prediction'] if candidates is None else candidates
        for key in ('prediction', 'trajectory', 'patch.diff', 'report.json', 'test_output.txt'):
            got = self.ids['package.' + key].copy()
            if key == 'test_output.txt':
                got.update(self.ids['package.test_output.txt.gz'])
            self.check_set('package.' + key, got, set() if key == 'trajectory' and without_trajs else want)
        if len(self.ids['package.prediction']) != 274:
            self.problem('package_prediction_count_not_274')
        for name in RESULTS | {'metadata.yaml', 'README.md'}:
            if self.scope['entry.' + name + '.files'] != 1:
                self.problem('missing_entry:' + name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--details', action='store_true', help='emit additional per-file JSON lines')
    parser.add_argument('--package', type=Path, help='audit only this package copy plus repository size inventory')
    parser.add_argument('--without-trajs', action='store_true', help='expect NO trajectories in the release, instead of a complete sanitized set')
    args = parser.parse_args()
    a = Audit(args.details)
    if args.package:
        a.package = args.package.absolute()
        if a.package.resolve() != a.package or not any((a.package / n).is_dir() for n in ('entry', 'submission-repo')):
            parser.exit(2, 'Expected a non-symlink package root containing entry/ or submission-repo/.\n')
    a.repo_inventory()
    candidates = None
    if not args.package:
        candidates = a.inputs()
        a.scope['attempt.candidates'] = len(candidates)
        if len(candidates) != 274:
            a.problem('candidate_count_not_274')
    a.release(candidates, args.without_trajs)
    hold = bool(a.problems) or any(k.startswith(('hold.', 'review.')) for group, c in a.totals.items() if group.startswith(('entry.', 'package.')) for k in c)
    emit({'decision': 'HOLD' if hold else 'manual_signoff_required', 'scope': a.scope, 'issues': a.problems,
          'counts': a.totals, 'files_with_pattern': a.affected, 'repository_metadata_only': a.inventory,
          'repository_files_over_100_MiB': a.large})
    return 2 if hold else 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, ValueError, RecursionError):
        emit({'decision': 'HOLD', 'issue': 'invalid_or_inaccessible_audit_scope'})
        sys.exit(2)
