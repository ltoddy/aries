"""Build or --verify this run's public tool-event projection. Run with python3 -IB."""

import argparse
from collections import Counter
from contextlib import contextmanager
import json
import os
from pathlib import Path
import re
import stat
import sys


BASE = Path(__file__).resolve().parent
PROJECTS = set('astropy__astropy django__django matplotlib__matplotlib mwaskom__seaborn pallets__flask psf__requests pydata__xarray pylint-dev__pylint pytest-dev__pytest scikit-learn__scikit-learn sphinx-doc__sphinx sympy__sympy'.split())
ROOTS = set('astropy django lib src sklearn sympy sphinx doc docs examples tests testing pylint requests xarray seaborn setup.py pyproject.toml'.split())
TOOLS = {'Read', 'Grep', 'Glob', 'Edit', 'MultiEdit', 'Write'}
STATES = {'pending', 'in_progress', 'completed', 'failed'}
TERMINAL = {'completed', 'failed'}
CALL = 'tool_call'
UPDATE = 'tool_call_update'
SKIP = {'agent_message_chunk', 'agent_thought_chunk', 'user_message_chunk'}
HUNK = ('old_start', 'old_lines', 'new_start', 'new_lines')
MAX = 8 * 1024 * 1024


class Hold(Exception):
    pass


def require(ok, reason):
    if not ok:
        raise Hold(reason)


@contextmanager
def directory(name, parent=None):
    fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_DIRECTORY, dir_fd=parent)
    try:
        yield fd
    finally:
        os.close(fd)


def read(fd, name):
    f = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=fd)
    with os.fdopen(f, 'rb') as stream:
        before = os.fstat(f)
        require(stat.S_ISREG(before.st_mode) and before.st_size <= MAX, 'not a bounded regular file')
        data = stream.read(MAX + 1)
        after = os.fstat(f)
        require(before.st_size == len(data) == after.st_size and before.st_mtime_ns == after.st_mtime_ns, 'file changed')
        return data


def pairs(items):
    d = dict(items)
    require(len(d) == len(items), 'duplicate JSON field')
    return d


def load(data):
    return json.loads(data, object_pairs_hook=pairs)


def encode(rows):
    return b''.join((json.dumps(r, ensure_ascii=True, sort_keys=True, separators=(',', ':')) + '\n').encode('ascii') for r in rows)


def number(v):
    require(type(v) is int and 0 <= v <= 1000000, 'invalid count or range')
    return v


def normal(p):
    if p == '.':
        return True
    if not isinstance(p, str) or len(p) > 240:
        return False
    parts = p.split('/')
    return (parts[0] in ROOTS and all(re.fullmatch(r'[A-Za-z0-9_][A-Za-z0-9_.-]{0,79}', s) and
            not re.search(r'(?i)credential|private[_-]?key|(?:^|[._-])(?:password|passwd|secret|token|api[_-]?key|id_rsa)(?:[._-]|$)|sk-|github_pat_|gh[pousr]_|hf_|AKIA[A-Z0-9]{16}|[a-f0-9]{24}', s) for s in parts))


def evidence(events, patch):
    known = {'.': 'workspace_root'}
    calls = {}

    def witness(p, why):
        if normal(p):
            known.setdefault(p, why)
            while '/' in p:
                p = p.rsplit('/', 1)[0]
                known.setdefault(p, 'observed_parent')

    for match in re.finditer(r'^diff --git a/([^ \t\r\n]+) b/\1$', patch, re.M):
        witness(match[1], 'patch_header')
    for e in events:
        if e['sessionUpdate'] == CALL:
            tool = e['name']
            p = e['rawInput'].get({'Glob': 'base_dir', 'Grep': 'path'}.get(tool, 'file_path'))
            calls[e['toolCallId']] = tool, p
        elif e['sessionUpdate'] == UPDATE and e['status'] == 'completed' and isinstance(e.get('rawOutput'), dict):
            tool, p = calls[e['toolCallId']]
            out = e['rawOutput']
            if not normal(p):
                continue
            if tool == 'Read' and re.match(r'^[ \t]*\d+→', out.get('content', '')):
                witness(p, 'numbered_read')
            elif tool in {'Edit', 'MultiEdit', 'Write'} and re.fullmatch(r'/(?:private/)?tmp/aries-lite-[A-Za-z0-9_-]+/work/' + re.escape(p), out.get('file_path', '')):
                witness(p, 'workspace_edit_receipt')
            elif tool in {'Grep', 'Glob'} and out.get('matches' if tool == 'Grep' else 'files'):
                witness(p, 'nonempty_search_result')
            if tool == 'Grep':
                for match in out.get('matches', []):
                    q = re.match(r'^([\w./-]+?)(?::\d+:|-\d+-|$)', match, re.ASCII)
                    if q and (p == '.' or q[1] == p or q[1].startswith(p + '/')):
                        witness(q[1], 'search_result_path')
            if tool == 'Glob':
                for f in out.get('files', []):
                    if p == '.' or f == p or f.startswith(p + '/'):
                        witness(f, 'search_result_path')
    return known


def summary(tool, out):
    result = {}
    if 'truncated' in out:
        require(type(out['truncated']) is bool, 'invalid truncation flag')
        result['truncated'] = out['truncated']
    if tool == 'Read' and isinstance(out.get('content'), str):
        lines = out['content'].split('\n')
        if lines[-1] == '':
            lines.pop()
        matches = [re.match(r'^[ \t]*([0-9]{1,7})→', line) for line in lines]
        if matches and all(matches):
            numbers = [number(int(m[1])) for m in matches]
            if numbers == list(range(numbers[0], numbers[0] + len(numbers))):
                result.update(first_line=numbers[0], last_line=numbers[-1], returned_lines=len(numbers))
    if tool in {'Grep', 'Glob'}:
        key = 'matches' if tool == 'Grep' else 'files'
        if key in out:
            require(isinstance(out[key], list), 'invalid search response')
            result['returned_entries'] = number(len(out[key]))
    if tool in {'Edit', 'MultiEdit', 'Write'}:
        for key in ('additions', 'deletions'):
            if key in out:
                result[key] = number(out[key])
        if 'structured_patch' in out:
            result['hunks'] = [{k: number(h[k]) for k in HUNK} for h in out['structured_patch']]
    return result


def project(events, patch, stats):
    known = evidence(events, patch)
    ids, starts, ends = {}, Counter(), Counter()
    rows = []
    for source_row, e in enumerate(events, 1):
        kind = e['sessionUpdate']
        if kind in SKIP:
            stats['omitted.' + kind] += 1
            continue
        require(kind in (CALL, UPDATE) and e.get('status') in STATES, 'unrecognized event or status')
        key = e['toolCallId']
        require(isinstance(key, str) and key, 'missing call identifier')
        if kind == CALL:
            tool, args = e['name'], e['rawInput']
            require(tool in TOOLS and isinstance(args, dict), 'unexpected tool or arguments')
            if key in ids:
                require(ids[key][1:] == (tool, args) and ends[key] == 0, 'ambiguous ID reuse')
            else:
                ids[key] = len(ids) + 1, tool, args
            starts[key] += 1
        require(key in ids, 'unbound update')
        cid, tool, args = ids[key]
        row = {'source_row': source_row, 'sessionUpdate': kind, 'call_id': cid, 'name': tool, 'status': e['status']}
        if kind == CALL:
            target = args.get({'Glob': 'base_dir', 'Grep': 'path'}.get(tool, 'file_path'))
            if normal(target) and target in known:
                row.update(path=target, path_evidence=known[target])
                stats['path.' + known[target]] += 1
            else:
                stats['path.omitted_no_safe_witness'] += 1
            if tool == 'Read':
                for k in ('offset', 'limit'):
                    if k in args:
                        row[k] = number(args[k])
            if tool == 'MultiEdit':
                require(isinstance(args['edits'], list), 'invalid edit list')
                row['requested_edits'] = number(len(args['edits']))
        else:
            ends[key] += e['status'] in TERMINAL
            if 'rawOutput' in e:
                require(isinstance(e['rawOutput'], dict), 'unrecognized result')
                details = summary(tool, e['rawOutput'])
                if details:
                    row['summary'] = details
                    stats['updates_with_summary'] += 1
        rows.append(row)
        stats[kind] += 1
    require(ids and starts == ends, 'incomplete call/terminal update coverage')
    stats['distinct_call_ids'] += len(ids)
    return rows


def verify_sequence(events, rows):
    actions = [(i, e) for i, e in enumerate(events, 1) if e['sessionUpdate'] in (CALL, UPDATE)]
    require(len(actions) == len(rows), 'event count differs')
    raw_to_public, public_to_raw, names = {}, {}, {}
    for (i, e), row in zip(actions, rows):
        key = e['toolCallId']
        cid = row['call_id']
        if e['sessionUpdate'] == CALL:
            if key not in raw_to_public:
                require(cid == len(raw_to_public) + 1, 'not first-seen numbering')
            names[key] = e['name']
        require(raw_to_public.setdefault(key, cid) == cid and public_to_raw.setdefault(cid, key) == key, 'non-bijective ID mapping')
        require((row['source_row'], row['sessionUpdate'], row['status'], row['name']) ==
                (i, e['sessionUpdate'], e['status'], names[key]), 'source sequence differs')


def collect(run, stats):
    result = {}
    with directory('attempts', run) as attempts:
        for iid in sorted(os.listdir(attempts)):
            project_name, sep, issue = iid.rpartition('-')
            require(project_name in PROJECTS and sep and re.fullmatch(r'[0-9]{1,7}', issue), 'unexpected attempt name')
            with directory(iid, attempts) as fd:
                completed = load(read(fd, 'status.json'))['status'] == 'completed'
                has_pred = 'prediction.jsonl' in os.listdir(fd)
                require(completed == has_pred, 'status/prediction mismatch')
                if not has_pred:
                    continue
                pred = load(read(fd, 'prediction.jsonl'))
                require(pred['instance_id'] == iid and pred['model_patch'], 'prediction identity mismatch')
                events = [load(l) for l in read(fd, 'trajectory.jsonl').splitlines()]
            rows = project(events, pred['model_patch'], stats)
            verify_sequence(events, rows)
            result[iid + '.jsonl'] = encode(rows)
    require(len(result) == 274, 'incomplete candidate set')
    return result


def process(verify):
    stats = Counter()
    with directory(BASE) as base, directory('run', base) as run:
        expected = collect(run, stats)
        if not verify:
            try:
                os.mkdir('public-trajs', mode=0o700, dir_fd=run)
            except FileExistsError:
                pass
        with directory('public-trajs', run) as dest:
            existing = set(os.listdir(dest))
            require(existing <= expected.keys(), 'unexpected output file')
            if verify:
                require(existing == expected.keys(), 'missing output file')
            for name in existing:
                require(read(dest, name) == expected[name], 'existing output differs; will not overwrite')
            for name in sorted(expected.keys() - existing):
                fd = os.open(name, os.O_WRONLY | os.O_NOFOLLOW | os.O_CREAT | os.O_EXCL, 0o600, dir_fd=dest)
                with os.fdopen(fd, 'wb') as stream:
                    stream.write(expected[name])
                stats['created'] += 1
            require(set(os.listdir(dest)) == expected.keys(), 'output coverage differs')
            for name, data in expected.items():
                require(read(dest, name) == data, 'output verification failed')
    stats['verified_files'] = len(expected)
    print(json.dumps(stats, sort_keys=True))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--verify', action='store_true', help='replay and check every output byte without writing')
    try:
        process(parser.parse_args().verify)
    except Hold as exc:
        sys.exit('HOLD: ' + str(exc))
    except (KeyError, TypeError, ValueError, OSError, RecursionError):
        sys.exit('HOLD: invalid or inaccessible file/record; no raw data reported')
