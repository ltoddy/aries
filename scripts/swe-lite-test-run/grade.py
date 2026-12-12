"""Grade one frozen prediction with the SWE-bench 5.0.2 Docker harness."""

import fcntl
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
from contextlib import closing, contextmanager
from importlib.metadata import version
from pathlib import Path
from types import SimpleNamespace


PLATFORM = "linux/amd64"
DATASET = "SWE-bench/SWE-bench_Lite"


class GradeError(RuntimeError):
    """No usable grade. Inspect the attempt log and retry grading, not solving."""


def _docker_host():
    context = os.environ.get("DOCKER_CONTEXT")
    if not context and os.environ.get("DOCKER_HOST"):
        return os.environ["DOCKER_HOST"]
    args = ["docker", "context", "inspect", "--format", "{{.Endpoints.docker.Host}}"]
    host = subprocess.check_output(args + ([context] if context else []), text=True, timeout=15).strip()
    if not host.startswith("unix:///"):
        raise GradeError("For a remote context set DOCKER_HOST and its transport settings explicitly")
    return host


def _isolate_docker(config):
    host = _docker_host()
    config.mkdir(mode=0o700)
    (config / "config.json").write_text("{}", encoding="utf-8")
    for key in ("DOCKER_CONTEXT", "DOCKER_AUTH_CONFIG", "REGISTRY_AUTH_FILE"):
        os.environ.pop(key, None)
    os.environ.update(DOCKER_HOST=host, DOCKER_CONFIG=str(config), DOCKER_DEFAULT_PLATFORM=PLATFORM)


@contextmanager
def _instance_image(client, ref):
    from docker.errors import ImageNotFound

    owned = None
    try:
        try:
            image = client.images.get(ref)
        except ImageNotFound:
            before = client.api.images(all=True)
            tag = ref if ":" in ref else f"{ref}:latest"
            if any(tag in (entry.get("RepoTags") or []) for entry in before):
                raise GradeError(f"Refusing to replace existing image {ref}")
            digest = None
            for event in client.api.pull(ref, platform=PLATFORM, auth_config={}, stream=True, decode=True):
                if "error" in event:
                    raise GradeError(f"Pull failed for {ref}: {event['error']}")
                match = re.fullmatch(r"Digest: (sha256:[0-9a-f]{64})", event.get("status", ""))
                if match:
                    digest = match[1]
            if not digest:
                raise GradeError(f"Daemon did not confirm the digest pulled for {ref}; not removing anything")
            image = client.images.get(f"{ref.split(':')[0]}@{digest}")
            if image.id not in {entry["Id"] for entry in before}:
                owned = image.id
        if (image.attrs["Os"], image.attrs["Architecture"]) != ("linux", "amd64"):
            raise GradeError(f"{ref} is not {PLATFORM}; not replacing it")
        yield image
    finally:
        if owned is not None:
            try:
                current = client.images.get(ref)
            except ImageNotFound:
                pass
            else:
                tags = {t.removeprefix("docker.io/") for t in current.tags}
                if current.id != owned or tags != {tag}:
                    raise GradeError(f"{ref} changed during grading; not removing it")
                client.images.remove(owned, force=False, noprune=True)


class _AttemptContainers:
    """Give run_instance create access but never a handle to someone else's container."""

    def __init__(self, client, ref, image_id):
        self.client = client
        self.ref = ref
        self.image_id = image_id
        self.created = None

    def get(self, name):
        from docker.errors import NotFound

        raise NotFound(f"{name} is not owned by this attempt")

    def create(self, *, image, **options):
        if image != self.ref:
            raise GradeError(f"Unexpected image: {image}")
        self.created = self.client.containers.create(image=self.image_id, platform=PLATFORM, **options)
        return self.created


def _evaluate(row, prediction, run_id):
    import docker
    from swebench.harness.run_evaluation import run_instance
    from swebench.harness.utils import make_test_spec

    spec = make_test_spec(row)
    with closing(docker.from_env(timeout=1800)) as client, _instance_image(client, spec.image) as image:
        containers = _AttemptContainers(client, spec.image, image.id)
        scoped = SimpleNamespace(images=SimpleNamespace(get=client.images.get), containers=containers)
        try:
            run_instance(spec, prediction, scoped, run_id, timeout=600)
        finally:
            if containers.created is not None:
                try:
                    containers.created.remove(force=True)
                except docker.errors.NotFound:
                    pass


def _outcome(summary, report, iid, empty):
    if empty and summary["empty_patch_ids"] == [iid]:
        return "empty_patch", False
    if summary["error_ids"] or summary["infra_failure_ids"] or summary["completed_ids"] != [iid]:
        raise GradeError(f"No usable official result for {iid}: {summary['failure_reasons']}")
    resolved = json.loads(report.read_text())[iid]["resolved"]
    if not isinstance(resolved, bool) or summary["resolved_ids" if resolved else "unresolved_ids"] != [iid]:
        raise GradeError(f"Inconsistent official report for {iid}")
    return ("resolved" if resolved else "unresolved"), resolved


def _worker(payload, attempt, run_id, config):
    row, prediction = json.loads(payload)
    digest = hashlib.sha256(payload).hexdigest()
    iid = row["instance_id"]
    model = prediction["model_name_or_path"].replace("/", "__")
    logs = Path.cwd() / "logs" / "run_evaluation" / run_id / model / iid
    report = logs / "report.json"
    empty = prediction["model_patch"] in (None, "")

    stamp = attempt.parent / "inputs.sha256"
    if stamp.exists():
        if stamp.read_text() != digest:
            raise GradeError(f"Inputs changed for frozen instance {iid}")
    else:
        if logs.exists():
            raise GradeError(f"Refusing to replace unowned logs: {logs}")
        stamp.write_text(digest)

    if not empty:
        _isolate_docker(config)
    from swebench.harness.reporting import make_run_report
    from swebench.harness.run_evaluation import read_run_metadata, write_run_metadata

    if read_run_metadata(run_id) is None:
        write_run_metadata(run_id, DATASET, "test", None)
    if logs.exists():
        logs.rename(attempt / "previous-logs")

    try:
        if not empty:
            _evaluate(row, prediction, run_id)
        summary = make_run_report({iid: prediction}, [row], run_id, report_dir=attempt)
        status, resolved = _outcome(json.loads(summary.read_text()), report, iid, empty)
        result = {
            "instance_id": iid,
            "run_id": run_id,
            "status": status,
            "resolved": resolved,
            "report_path": None if empty else str(report),
            "summary_path": str(summary),
        }
        (attempt / "result.json").write_text(json.dumps(result))
    except BaseException:
        if logs.exists():
            logs.rename(attempt / "failed-logs")
        raise


def grade(row: dict, prediction: dict, run_dir: Path) -> dict:
    """Return a JSON-ready verdict. report_path is None for an official empty patch.

    ValueError denotes invalid input. GradeError denotes a failed grading attempt,
    not an unresolved prediction. Call again with the same frozen inputs to retry.
    """
    iid = row.get("instance_id")
    if not isinstance(iid, str) or not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]*", iid):
        raise ValueError("Invalid instance_id")
    if iid != prediction.get("instance_id") or "model_patch" not in prediction:
        raise ValueError("Prediction must identify this instance and include model_patch")
    if prediction["model_patch"] is not None and not isinstance(prediction["model_patch"], str):
        raise ValueError("model_patch must be a string or None")
    model = prediction.get("model_name_or_path")
    if not isinstance(model, str) or model.replace("/", "__") in ("", ".", "..", "run.json"):
        raise ValueError("Invalid model_name_or_path")
    if not re.fullmatch(r"swebench/sweb\.eval\.x86_64\.[a-z0-9_.-]+(?::[\w.-]+)?", row.get("image") or ""):
        raise ValueError("Expected the official x86_64 row['image']")

    root = run_dir.resolve()
    run_id = "aries-lite-test-" + hashlib.sha256(os.fsencode(root)).hexdigest()[:16]
    case = root / "grading" / iid
    case.mkdir(parents=True, exist_ok=True)
    attempt = Path(tempfile.mkdtemp(prefix="attempt-", dir=case))
    payload = json.dumps([row, prediction], sort_keys=True).encode()
    log = attempt / "worker.log"
    with log.open("wb") as output:
        proc = subprocess.run(
            [sys.executable, "-I", "-B", str(Path(__file__).resolve()), str(attempt), run_id],
            cwd=root, input=payload, stdout=output, stderr=subprocess.STDOUT,
        )
    if proc.returncode != 0:
        raise GradeError(f"{iid}: grading failed (exit {proc.returncode}); see {log}")
    return json.loads((attempt / "result.json").read_text())


if __name__ == "__main__":
    attempt, run_id = Path(sys.argv[1]), sys.argv[2]
    if version("swebench") != "5.0.2":
        raise GradeError("The grading interpreter must have swebench==5.0.2")
    payload = sys.stdin.buffer.read()
    with (attempt.parent.parent / "grade.lock").open("a") as lock, tempfile.TemporaryDirectory() as tmp:
        fcntl.flock(lock, fcntl.LOCK_EX)
        os.environ.update(PYTHON_DOTENV_DISABLED="1", HF_HOME=tmp, XDG_CACHE_HOME=tmp)
        _worker(payload, attempt, run_id, Path(tmp) / "docker")
