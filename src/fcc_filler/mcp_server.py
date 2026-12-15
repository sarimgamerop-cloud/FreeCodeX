"""Harness MCP server (stdio, no dependencies).

Add it to an MCP client (Claude Code, Claude Desktop, ...) as the command `fcc-filler mcp`.
Tools:
  fcc_start            start the browser + automation (+ dashboard)
  fcc_status           read the live status (passed, current step, checkpoints, repairs)
  fcc_list_tasks       labs / workshop last steps waiting for code
  fcc_get_task         full task: instructions, tests, starter files, workshop step log
  fcc_submit_solution  give the finished code; the running automation picks it up
"""

import json
import subprocess
import sys

from . import ai
from .status import DEFAULT_STATUS

TOOLS = [
    {"name": "fcc_start", "description": "Start fcc-filler (opens freeCodeCamp, runs, serves the dashboard).",
     "inputSchema": {"type": "object", "properties": {"mode": {"type": "string", "enum": ["all", "quizzes", "workshops", "labs"]}}}},
    {"name": "fcc_status", "description": "Live progress of the automation.", "inputSchema": {"type": "object", "properties": {}}},
    {"name": "fcc_list_tasks", "description": "Steps waiting for AI-written code.", "inputSchema": {"type": "object", "properties": {}}},
    {"name": "fcc_get_task", "description": "One waiting task with instructions, tests, starter files and the step log.",
     "inputSchema": {"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]}},
    {"name": "fcc_submit_solution", "description": "Submit complete file contents for a task.",
     "inputSchema": {"type": "object", "properties": {"id": {"type": "string"}, "files": {"type": "object", "additionalProperties": {"type": "string"}}}, "required": ["id", "files"]}},
]


def call(name, args):
    ai.INBOX.mkdir(parents=True, exist_ok=True)
    ai.OUTBOX.mkdir(parents=True, exist_ok=True)
    if name == "fcc_start":
        proc = subprocess.Popen([sys.executable, "-m", "fcc_filler", "start", "--ai", "mcp",
                                 "--mode", args.get("mode", "all")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return "started (pid %d). Dashboard: http://127.0.0.1:8765" % proc.pid
    if name == "fcc_status":
        try:
            return open(DEFAULT_STATUS, encoding="utf-8").read()
        except OSError:
            return "no run yet"
    if name == "fcc_list_tasks":
        return json.dumps(sorted(p.stem for p in ai.INBOX.glob("*.json")))
    if name == "fcc_get_task":
        path = ai.INBOX / (args["id"] + ".json")
        return path.read_text(encoding="utf-8") if path.exists() else "no such task"
    if name == "fcc_submit_solution":
        (ai.OUTBOX / (args["id"] + ".json")).write_text(json.dumps(args["files"]), encoding="utf-8")
        return "accepted"
    raise ValueError("unknown tool " + name)


def reply(msg_id, result=None, error=None):
    body = {"jsonrpc": "2.0", "id": msg_id}
    body.update({"error": error} if error else {"result": result})
    sys.stdout.write(json.dumps(body) + "\n")
    sys.stdout.flush()


def serve():
    for line in sys.stdin:
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        method, msg_id = msg.get("method"), msg.get("id")
        if msg_id is None:
            continue
        if method == "initialize":
            reply(msg_id, {"protocolVersion": "2024-11-05", "capabilities": {"tools": {}},
                           "serverInfo": {"name": "fcc-filler-harness", "version": "0.4.0"}})
        elif method == "tools/list":
            reply(msg_id, {"tools": TOOLS})
        elif method == "tools/call":
            params = msg.get("params", {})
            try:
                text = call(params.get("name"), params.get("arguments") or {})
                reply(msg_id, {"content": [{"type": "text", "text": text}]})
            except Exception as exc:  # noqa: BLE001 - report to the client, keep serving
                reply(msg_id, {"content": [{"type": "text", "text": "error: %s" % exc}], "isError": True})
        else:
            reply(msg_id, error={"code": -32601, "message": "method not found"})
