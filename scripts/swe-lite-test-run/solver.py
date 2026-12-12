"""One reviewed SWE-Lite maintenance instance, one Aries ACP session, one prompt.

solve(row, run_dir) reserves run_dir/instance_id permanently. Inspect status.json
on failure; never delete the reservation to resume a benchmark run. Only a
successful end_turn with an observed edit and a nonempty patch yields a prediction.
The caller owns the run root and must use the same root for the whole experiment.
"""

import asyncio
from contextlib import contextmanager, suppress
import hashlib
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import re
import secrets
import shutil
import subprocess
import tempfile
import threading
import time
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener


_TOOLS = {
    "Read": "file_path offset limit",
    "Glob": "pattern base_dir full_path hidden respect_ignore limit",
    "Grep": "pattern path globs output_mode case boundary fixed_strings show_line_numbers context max_count hidden respect_ignore max_results",
    "Edit": "file_path old_text new_text replace_all",
    "MultiEdit": "file_path edits",
    "Write": "file_path content",
}
_WRITE = {"Edit", "MultiEdit", "Write"}
_STATE = Path(".local/share/aries-workspace/settings.json")
_LIMIT = 32 * 1024 * 1024
_PROMPT = (
    "Fix the issue below in the baseline source tree. Use only Read, Glob, Grep, "
    "Edit, MultiEdit and Write, with repository-relative paths. Do not change tests. "
    "Do not run commands, access the network, history, other directories or reference "
    "solutions. Make the minimal source change and briefly describe it.\n\nIssue:\n"
)


class SolverError(RuntimeError):
    """Safe to include in run records; messages must not contain raw protocol data."""


def _require(ok, reason):
    if not ok:
        raise SolverError(reason)


def _json(value):
    return json.dumps(value, ensure_ascii=True, separators=(",", ":"), allow_nan=False)


def _sync_dir(path):
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def _save(path, data):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
        f.write(data.encode("utf-8"))
        f.flush()
        os.fsync(f.fileno())
    os.replace(f.name, path)
    _sync_dir(path.parent)


def _active_model():
    settings = json.loads((Path.home() / _STATE).read_bytes())
    models = settings["models"]
    active = settings.get("active")
    model = next((m for m in models if [m["provider"], m["model"]] == active), None) if active else models[0]
    _require(model and all(isinstance(model[k], str) for k in ("provider", "model", "base-url", "api-key")),
             "invalid default Aries model configuration")
    url = urlsplit(model["base-url"])
    _require(url.hostname and url.username is None and not url.query and not url.fragment and
             (url.scheme == "https" or (url.scheme == "http" and url.hostname in {"127.0.0.1", "::1", "localhost"})),
             "default endpoint must use HTTPS or loopback HTTP")
    return {k: model[k] for k in ("provider", "model", "base-url", "api-key")}


def _git_runner(root, work):
    exe = shutil.which("git")
    _require(exe, "git not found")
    env = {"HOME": str(root), "PATH": os.defpath, "LC_ALL": "C", "GIT_CONFIG_NOSYSTEM": "1",
           "GIT_CONFIG_GLOBAL": os.devnull, "GIT_TERMINAL_PROMPT": "0", "GIT_ATTR_NOSYSTEM": "1",
           "GIT_ALLOW_PROTOCOL": "https"}
    env.update((k, v) for k, v in os.environ.items() if k.lower() in
               {"https_proxy", "http_proxy", "all_proxy", "no_proxy", "ssl_cert_file", "ssl_cert_dir"})
    args = [exe, "-c", "core.hooksPath=/dev/null", "-c", "core.symlinks=false", "-c", "core.autocrlf=false",
            "-c", "credential.helper=", "-c", "http.followRedirects=false", "-c", "protocol.version=2",
            "--git-dir", str(root / "git"), "--work-tree", str(work)]

    def git(*cmd):
        result = subprocess.run([*args, *cmd], env=env, cwd=work, stdin=subprocess.DEVNULL,
                                stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=240)
        _require(result.returncode == 0, f"git {cmd[0]} failed ({result.returncode})")
        return result.stdout

    return git


def _checkout(git, work, repo, sha):
    git("init", "--template=")
    git("fetch", "--depth=1", "--no-tags", "--no-recurse-submodules", f"https://github.com/{repo}.git", sha)
    _require(git("rev-parse", "FETCH_HEAD^{commit}").decode().strip() == sha, "baseline SHA mismatch")
    git("read-tree", "--reset", "-u", sha)
    _require(not any(os.path.lexists(work / name) for name in (".agents", ".git")),
             "workspace extension or metadata directory not allowed")
    _require(not any(p.is_symlink() for p in work.rglob("*")), "unexpected live link in checkout")
    git("add", "--all", "--force", "--", ".")
    _require(git("write-tree") == git("rev-parse", sha + "^{tree}"), "checkout does not round-trip to baseline tree")


def _safe_arguments(work, name, encoded):
    _require(name in _TOOLS, "tool outside allowlist")
    args = json.loads(encoded)
    _require(isinstance(args, dict) and args.keys() <= set(_TOOLS[name].split()), "unknown tool argument")
    field = {"Grep": "path", "Glob": "base_dir"}.get(name, "file_path")
    raw = args.get(field)
    if raw is None and name in ("Glob", "Grep"):
        raw = "."
    _require(isinstance(raw, str) and raw and "\x00" not in raw, "invalid workspace path")
    p = Path(raw)
    if p.is_absolute():
        _require(p.is_relative_to(work), "non-workspace path")
        p = p.relative_to(work)
    _require(not any(x.casefold() in {"..", ".git", ".agents", "..namedfork"} for x in p.parts), "non-workspace path")
    _require((work / p).resolve().is_relative_to(work), "path leaves workspace")
    args[field] = str(p)
    if name in ("Grep", "Glob"):
        args["respect_ignore"] = False
    if name in _WRITE:
        _require(p.parts and not any(x.lower() in {"test", "tests", "testing"} for x in p.parts)
                 and not p.name.lower().startswith("test_") and not p.name.lower().endswith("_test.py"),
                 "test modification not allowed")
    return _json(args)


def _pick(obj, *fields):
    return {k: obj[k] for k in fields if k in obj}


def _response_item(work, item):
    kind = item["type"]
    if kind == "reasoning":
        return None
    if kind == "function_call":
        return {**_pick(item, "type", "id", "status", "call_id", "name"),
                "arguments": _safe_arguments(work, item["name"], item["arguments"])}
    _require(kind == "message" and item["role"] == "assistant", "unexpected model output item")
    content = []
    for part in item["content"]:
        _require(part["type"] in ("output_text", "refusal"), "unsupported message part")
        content.append(_pick(part, "type", "text", "refusal"))
    return {**_pick(item, "type", "id", "role", "status", "phase"), "content": content}


def _response_frames(work, frames):
    """Never deliver a tool fragment. Rig accepts complete output_item.done items."""
    for frame in frames:
        kind = frame["type"]
        common = _pick(frame, "type", "sequence_number", "output_index", "content_index", "item_id")
        if kind in ("response.output_text.delta", "response.refusal.delta"):
            yield {**common, "delta": frame["delta"]}
        elif kind == "response.output_item.done":
            item = _response_item(work, frame["item"])
            if item is not None:
                yield {**common, "item": item}
        elif kind == "response.completed":
            obj = frame["response"]
            _require(obj["status"] == "completed", "incomplete model response")
            output = [_response_item(work, i) for i in obj["output"]]
            yield {**common, "response": {**_pick(obj, "id", "object", "status", "model", "usage"),
                                          "output": [i for i in output if i is not None]}}
            return
        elif kind in ("error", "response.failed", "response.incomplete"):
            raise SolverError("model stream failed")
    raise SolverError("model stream ended before completion")


def _chat_frames(work, frames):
    calls = {}
    finished = False
    for frame in frames:
        envelope = _pick(frame, "id", "object", "created", "model", "usage")
        choices = frame["choices"]
        if not choices:
            yield {**envelope, "choices": []}
            continue
        _require(len(choices) == 1 and not finished, "unexpected chat choice")
        choice = choices[0]
        delta = choice["delta"]
        for fragment in delta.get("tool_calls") or []:
            index = fragment["index"]
            call = calls.setdefault(index, {"id": "", "name": "", "arguments": ""})
            call["id"] += fragment.get("id") or ""
            for k in ("name", "arguments"):
                call[k] += fragment.get("function", {}).get(k) or ""
        visible = _pick(delta, "role", "content", "refusal")
        _require(visible.get("role") in (None, "assistant") and all(v is None or isinstance(v, str)
                                                                    for v in visible.values()), "unsupported chat delta")
        reason = choice.get("finish_reason")
        if reason:
            _require(reason == ("tool_calls" if calls else "stop"), "incomplete chat completion")
            finished = True
            if calls:
                visible["tool_calls"] = [
                    {"index": i, "type": "function", "id": c["id"], "function": {
                        "name": c["name"], "arguments": _safe_arguments(work, c["name"], c["arguments"])}}
                    for i, c in sorted(calls.items())]
        if visible or reason:
            yield {**envelope, "choices": [{"index": 0, "delta": visible, "finish_reason": reason}]}
    _require(finished, "chat stream ended before completion")


def _sse(response, armed):
    total = 0
    for line in iter(lambda: response.readline(_LIMIT + 1), b""):
        _require(armed.is_set(), "session closed")
        total += len(line)
        _require(total <= _LIMIT, "model turn exceeded size limit")
        if line.startswith(b"data:"):
            data = line[5:].strip()
            if data == b"[DONE]":
                return
            yield json.loads(data)


class _NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


@contextmanager
def _model_gate(work, model):
    """A per-session loopback adapter, not a general proxy or an ACP permission prompt.

    The 0.1.0 main agent registers ALL_TOOL_NAMES and its built-in Read accepts
    absolute paths. Filter both directions before dispatch, not after an ACP update.
    Only this adapter holds the real credential. Never log HTTP bodies or headers.
    """
    token = secrets.token_urlsafe(32)
    failed = threading.Event()
    armed = threading.Event()
    seen = set()
    opener = build_opener(_NoRedirect())

    class Handler(BaseHTTPRequestHandler):
        timeout = 10

        def log_message(self, *args):
            pass

        def do_POST(self):
            if (not armed.is_set() or failed.is_set() or
                self.headers.get("Authorization") != f"Bearer {token}" or
                self.path not in ("/v1/responses", "/v1/chat/completions")):
                self.send_error(403)
                return
            started = False
            try:
                length = int(self.headers["Content-Length"])
                _require(0 < length <= _LIMIT, "invalid request size")
                req = json.loads(self.rfile.read(length))
                if req.get("stream") is not True or not req.get("tools"):
                    self.send_error(403)
                    return
                _require(req["model"] == model["model"], "model selection changed")
                chat = self.path.endswith("completions")
                tools = [(t, t.get("function", {}) if chat else t) for t in req["tools"] if t["type"] == "function"]
                allowed = {spec["name"]: t for t, spec in tools if spec.get("name") in _TOOLS}
                _require(allowed.keys() == _TOOLS.keys(), "required tool definitions unavailable")
                req["tools"] = [allowed[name] for name in _TOOLS]
                data = _json(req).encode()
                digest = hashlib.sha256(data).digest()
                _require(digest not in seen, "repeated model turn refused")
                seen.add(digest)
                url = model["base-url"].rstrip("/") + self.path.removeprefix("/v1")
                headers = {"Content-Type": "application/json", "Accept": "text/event-stream",
                           "Authorization": "Bearer " + model["api-key"]}
                with opener.open(Request(url, data, headers), timeout=120) as upstream:
                    _require(upstream.headers.get_content_type() == "text/event-stream", "expected model event stream")
                    self.send_response(200)
                    self.send_header("Content-Type", "text/event-stream")
                    self.end_headers()
                    started = True
                    project = _chat_frames if chat else _response_frames
                    for frame in project(work, _sse(upstream, armed)):
                        self.wfile.write(b"data: " + _json(frame).encode() + b"\n\n")
                    if chat:
                        self.wfile.write(b"data: [DONE]\n\n")
            except Exception as exc:
                self.server.failure = str(exc) if isinstance(exc, SolverError) else type(exc).__name__
                failed.set()
                if not started:
                    with suppress(OSError):
                        self.send_error(403)

    class Server(HTTPServer):
        def handle_error(self, *args):
            self.failure = "local transport failure"
            failed.set()

    with Server(("127.0.0.1", 0), Handler) as server:
        server.failure = None
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield ({"provider": model["provider"], "model": model["model"], "api-key": token,
                    "base-url": f"http://127.0.0.1:{server.server_port}/v1"}, armed, server)
        finally:
            armed.clear()
            server.shutdown()
            thread.join()


def _visible(update):
    kind = update.get("sessionUpdate")
    if kind in ("tool_call", "tool_call_update"):
        return _pick(update, "sessionUpdate", "toolCallId", "name", "kind", "status", "title", "rawInput", "rawOutput")
    if kind == "agent_message_chunk" and update["content"].get("type") == "text":
        return {"sessionUpdate": kind, "text": update["content"]["text"]}
    return None


async def _session(exe, home, work, model, prompt, trace, arm, before_prompt):
    proc = await asyncio.create_subprocess_exec(
        exe, "acp", cwd=work, env={"HOME": str(home), "PATH": os.devnull, "RUST_LOG": "off", "NO_COLOR": "1"},
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, limit=_LIMIT)
    sid = None
    edited = set()

    async def rpc(number, method, params):
        packet = {"jsonrpc": "2.0", "id": number, "method": method, "params": params}
        proc.stdin.write((_json(packet) + "\n").encode())
        await proc.stdin.drain()
        while line := await proc.stdout.readline():
            msg = json.loads(line)
            if "method" not in msg:
                _require(msg.get("id") == number and "result" in msg, f"ACP {method} failed")
                return msg["result"]
            _require("id" not in msg, "unexpected ACP client request")
            p = msg.get("params", {})
            if sid and msg["method"] == "session/update" and p.get("sessionId") == sid:
                event = _visible(p["update"])
                if event:
                    trace.write(_json({"time": time.time(), **event}) + "\n")
                    trace.flush()
                    if event["sessionUpdate"] == "tool_call" and event.get("name") in _WRITE:
                        edited.add(event["rawInput"]["file_path"])
        raise SolverError("ACP closed before reply")

    try:
        init = await rpc(1, "initialize", {"protocolVersion": 1, "clientCapabilities": {}})
        _require(init.get("protocolVersion") == 1, "unsupported ACP version")
        session = await rpc(2, "session/new", {"cwd": str(work), "mcpServers": []})
        sid = session["sessionId"]
        options = {o["id"]: o.get("currentValue") for o in session["configOptions"]}
        _require(options.get("sandbox mode") == "workspace-write" and options.get("model") == model,
                 "unexpected Aries session configuration")
        await rpc(3, "session/set_title", {"sessionId": sid, "title": "Reviewed maintenance task"})
        before_prompt(sid)
        arm.set()
        res = await rpc(4, "session/prompt", {"sessionId": sid, "prompt": [{"type": "text", "text": prompt}]})
        _require(res.get("stopReason") == "end_turn" and edited, "no completed ACP turn with an observed edit")
        return res["stopReason"], edited
    finally:
        arm.clear()
        if proc.returncode is None:
            with suppress(ProcessLookupError):
                proc.kill()
        await proc.communicate()


def solve(row: dict, run_dir: Path) -> dict:
    """Return instance_id, model_name_or_path and model_patch, or raise without retry."""
    _require(set(row) == {"instance_id", "repo", "base_commit", "problem_statement"} and
             all(isinstance(v, str) and v for v in row.values()), "expected exactly four nonempty string fields")
    iid, repo, sha = row["instance_id"], row["repo"], row["base_commit"]
    slug = r"[A-Za-z0-9][A-Za-z0-9_.-]*"
    _require(re.fullmatch(slug, iid) and re.fullmatch(slug + "/" + slug, repo) and
             re.fullmatch("[a-f0-9]{40}", sha), "invalid instance, repository or commit")
    run_dir.mkdir(mode=0o700, parents=True, exist_ok=True)
    out = run_dir.resolve() / iid
    out.mkdir(mode=0o700, exist_ok=False)
    _sync_dir(out.parent)
    start = time.monotonic()
    prompt = _PROMPT + row["problem_statement"]
    record = {"instance_id": iid, "started_at": time.time(), "status": "preparing"}

    def status(state, **values):
        record.update(values, status=state, elapsed_seconds=round(time.monotonic() - start, 3))
        _save(out / "status.json", _json(record) + "\n")

    try:
        _save(out / "attempt.json", _json({**row, "prompt": prompt, "tools": sorted(_TOOLS)}) + "\n")
        status("preparing")
        with (out / "trajectory.jsonl").open("x", encoding="utf-8") as trace, \
             tempfile.TemporaryDirectory(prefix="aries-lite-", dir="/tmp") as tmp:
            root = Path(tmp).resolve()
            home, work = root / "home", root / "work"
            work.mkdir()
            home.mkdir()
            git = _git_runner(root, work)
            _checkout(git, work, repo, sha)
            exe = shutil.which("aries")
            _require(exe, "aries not found")
            model = _active_model()
            label = model["provider"] + "/" + model["model"]
            with _model_gate(work, model) as (local, arm, gate):
                config = home / _STATE
                config.parent.mkdir(parents=True)
                _save(config, _json({"models": [local], "nickname": "solver"}))

                def before_prompt(sid):
                    status("prompt_reserved", session_id=sid, model=label, prompt_reserved_at=time.time(),
                           aries_sha256=hashlib.sha256(Path(exe).read_bytes()).hexdigest())

                session = _session(exe, home, work, label, prompt, trace, arm, before_prompt)
                try:
                    record["stop_reason"], edited = asyncio.run(asyncio.wait_for(session, 600))
                except Exception:
                    if gate.failure:
                        raise SolverError("model gate: " + gate.failure) from None
                    raise
            _require(not gate.failure, "model gate did not finish cleanly")
            git("add", "--all", "--force", "--", ".")
            changed = git("diff", "--cached", "--name-only", "--no-renames", "-z", sha, "--").split(b"\0")
            _require(all(os.fsdecode(p) in edited for p in changed if p), "patch contains a path not observed in ACP edits")
            patch = git("diff", "--cached", "--no-ext-diff", "--no-textconv", "--no-renames", "--binary", sha, "--").decode("utf-8")
            _require(patch.strip(), "empty patch")
        prediction = {"instance_id": iid, "model_name_or_path": "Aries-" + model["model"], "model_patch": patch}
        _save(out / "model.patch", patch)
        _save(out / "prediction.jsonl", _json(prediction) + "\n")
        status("completed")
        return prediction
    except BaseException as exc:
        reason = str(exc) if isinstance(exc, SolverError) else type(exc).__name__
        status("failed", reason=reason)
        if isinstance(exc, (KeyboardInterrupt, SystemExit)):
            raise
        raise SolverError(reason) from None
