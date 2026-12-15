"""AI help for labs and the last step of a workshop.

Two ways in, same result (a dict of file label -> full file content):

  api  your own key: ANTHROPIC_API_KEY (model: FCC_MODEL). The agent is called directly.
  mcp  the harness MCP: the task is written to the inbox folder, an MCP client connected to
       `fcc-filler mcp` reads it (fcc_get_task), writes the code (fcc_submit_solution), and the
       run picks the answer up from the outbox folder.

For the last step of a workshop the agent also gets the step log of that workshop: the
instructions and the final code of every earlier step, so the last file builds on them.
"""

import json
import os
import re
import time
import urllib.request
from pathlib import Path

ROOT = Path(os.environ.get("FCC_AI_DIR") or (Path.home() / ".fcc-filler-ai"))
INBOX, OUTBOX = ROOT / "inbox", ROOT / "outbox"
API_URL = "https://api.anthropic.com/v1/messages"
DEFAULT_MODEL = "claude-sonnet-5-5"

SYSTEM = (
    "You write the code for one freeCodeCamp step. Reply with ONE JSON object and nothing else: "
    "keys are the file names given in `files`, values are the COMPLETE new content of each file. "
    "Satisfy every test in `tests`. Keep what the starter code already has unless a test needs a change."
)


def task_key(spec):
    return re.sub(r"[^A-Za-z0-9_.-]+", "_", "%s__%s" % (spec["block"], spec["slug"]))


def build_task(spec, entry, history, errors=None):
    """spec: {block, slug, index, kind, last_step}. entry: todo_entry(...). history: earlier steps."""
    meta = entry.get("_spec", {})
    return {
        "id": task_key(spec), "block": spec["block"], "slug": spec["slug"], "index": spec["index"],
        "kind": spec["kind"], "last_step_of_workshop": spec.get("last_step", False),
        "title": meta.get("title"), "description": meta.get("description"),
        "instructions": meta.get("instructions"), "tests": meta.get("tests", []),
        "files": {k: v for k, v in entry.items() if not k.startswith("_")},
        "step_log": history, "previous_errors": errors or [],
    }


def parse_files(text, labels):
    """Pull a {label: content} object out of a model reply. Returns None if it is unusable."""
    text = (text or "").strip()
    fence = re.search(r"```(?:json)?\s*(.*?)```", text, re.S)
    if fence:
        text = fence.group(1).strip()
    try:
        data = json.loads(text)
    except ValueError:
        start, end = text.find("{"), text.rfind("}")
        if start < 0 or end <= start:
            return None
        try:
            data = json.loads(text[start:end + 1])
        except ValueError:
            return None
    if not isinstance(data, dict):
        return None
    files = {k: v for k, v in data.items() if isinstance(v, str) and not k.startswith("_")}
    if labels:
        files = {k: v for k, v in files.items() if k in labels}
    return files or None


class Agent:
    def __init__(self, backend="api", key=None, model=None, timeout=900, poll=3.0, note=None, log=print):
        self.backend = backend
        self.key = key or os.environ.get("ANTHROPIC_API_KEY")
        self.model = model or os.environ.get("FCC_MODEL") or DEFAULT_MODEL
        self.timeout, self.poll, self.note, self.log = timeout, poll, note or (lambda **k: None), log
        if backend == "mcp":
            INBOX.mkdir(parents=True, exist_ok=True)
            OUTBOX.mkdir(parents=True, exist_ok=True)

    def ready(self):
        return self.backend == "mcp" or bool(self.key)

    def solve(self, task):
        """Return {label: content} or None."""
        self.note(calls=1)
        labels = set(task["files"])
        if self.backend == "mcp":
            return self._via_mcp(task, labels)
        return self._via_api(task, labels)

    # -- own API key ------------------------------------------------------
    def _via_api(self, task, labels):
        body = json.dumps({"model": self.model, "max_tokens": 8000, "system": SYSTEM,
                           "messages": [{"role": "user", "content": json.dumps(task, ensure_ascii=False)}]})
        request = urllib.request.Request(API_URL, data=body.encode("utf-8"), headers={
            "content-type": "application/json", "x-api-key": self.key, "anthropic-version": "2023-06-01"})
        try:
            with urllib.request.urlopen(request, timeout=120) as response:
                data = json.loads(response.read().decode("utf-8"))
        except Exception as exc:  # noqa: BLE001 - a failed call must not stop the run
            self.log("  AI-FAIL", type(exc).__name__, str(exc)[:90])
            return None
        text = "".join(b.get("text", "") for b in data.get("content", []) if b.get("type") == "text")
        return parse_files(text, labels)

    # -- harness MCP ------------------------------------------------------
    def _via_mcp(self, task, labels):
        (INBOX / (task["id"] + ".json")).write_text(json.dumps(task, ensure_ascii=False, indent=2), encoding="utf-8")
        answer = OUTBOX / (task["id"] + ".json")
        if answer.exists():
            answer.unlink()
        self.log("  AI-WAIT", task["id"], "(waiting for an MCP client, up to %ds)" % self.timeout)
        self.note(waiting=1)
        deadline = time.time() + self.timeout
        try:
            while time.time() < deadline:
                if answer.exists():
                    files = parse_files(answer.read_text(encoding="utf-8"), labels)
                    answer.unlink()
                    return files
                time.sleep(self.poll)
        finally:
            self.note(waiting=0)
            try:
                (INBOX / (task["id"] + ".json")).unlink()
            except OSError:
                pass
        self.log("  AI-TIMEOUT", task["id"])
        return None
