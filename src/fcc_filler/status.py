"""Live status file: the runner writes it, the dashboard and the MCP server read it."""

import json
import os
import re
import threading
import time

from .course import LAB_TYPES, QUIZ, QUIZ_BLOCK, WORKSHOP

DEFAULT_STATUS = os.path.join(os.path.expanduser("~"), "fcc-filler-status.json")
_HEADER = re.compile(r"(\d+) of (\d+) steps complete")
_CERT = re.compile(r"certification: (.*)$")
_MAX_EVENTS = 150


def kind_name(step_type):
    if step_type in LAB_TYPES:
        return "lab"
    if step_type == WORKSHOP:
        return "workshop"
    if step_type in (QUIZ, QUIZ_BLOCK):
        return "mcq"
    return "other"


def _level(text):
    for word, level in (("FAIL", "err"), ("ERROR", "err"), ("REPAIR", "fix"), ("CHECKPOINT", "check"),
                        ("AI", "ai"), ("PASS", "ok")):
        if word in text:
            return level
    return "info"


class Status:
    def __init__(self, path=None, steps=(), superblock="", ai_backend="off"):
        self.path = path or DEFAULT_STATUS
        self.lock = threading.Lock()
        self.steps = list(steps)
        self.done = set()
        self.state = "running"
        self.started = time.time()
        self.current = {}
        self.events = []
        self.recent = []
        self.checkpoints = []
        self.site = {}
        self.counts = {}
        self.ai = {"backend": ai_backend, "calls": 0, "waiting": 0}
        self.superblock = superblock
        self.blocks = {}
        for step in self.steps:
            block = self.blocks.setdefault(step["block"], {"name": step["block"], "total": 0, "done": 0,
                                                           "kind": kind_name(step["type"])})
            block["total"] += 1
            if step["type"] in LAB_TYPES:
                block["kind"] = "lab"
        self.write()

    def snapshot(self):
        totals, done = {}, {}
        for index, step in enumerate(self.steps):
            kind = kind_name(step["type"])
            totals[kind] = totals.get(kind, 0) + 1
            if index in self.done:
                done[kind] = done.get(kind, 0) + 1
        return {
            "superblock": self.superblock, "state": self.state, "started": self.started,
            "updated": time.time(), "total": len(self.steps), "passed": len(self.done),
            "totals": totals, "done": done, "counts": self.counts, "current": self.current,
            "site": self.site, "ai": self.ai, "blocks": list(self.blocks.values()),
            "recent": self.recent[-40:], "checkpoints": self.checkpoints[-12:], "events": self.events,
        }

    def write(self):
        try:
            tmp = self.path + ".tmp"
            with open(tmp, "w", encoding="utf-8") as handle:
                json.dump(self.snapshot(), handle)
            os.replace(tmp, self.path)
        except OSError:
            pass

    def event(self, text):
        with self.lock:
            self.events.append({"t": time.time(), "level": _level(text), "text": text.strip()})
            del self.events[:-_MAX_EVENTS]
            header = _HEADER.search(text) if text.startswith("CHECKPOINT") else None
            if header:
                cert = _CERT.search(text)
                self.site = {"passed": int(header.group(1)), "total": int(header.group(2)),
                             "cert": cert.group(1) if cert else ""}
                self.checkpoints.append({"t": time.time(), "text": text})
            self.write()

    def begin(self, index, step, kind):
        with self.lock:
            self.current = {"index": index, "slug": step["slug"], "block": step["block"], "kind": kind}
            self.write()

    def step(self, index, status, slug, detail=""):
        with self.lock:
            self.counts[status] = self.counts.get(status, 0) + 1
            if status == "PASS" and index not in self.done and index < len(self.steps):
                self.done.add(index)
                self.blocks[self.steps[index]["block"]]["done"] += 1
            self.recent.append({"t": time.time(), "index": index, "slug": slug, "status": status,
                                "kind": self.current.get("kind", ""), "detail": detail[:120]})
            self.write()

    def ai_note(self, calls=0, waiting=0):
        with self.lock:
            self.ai["calls"] += calls
            self.ai["waiting"] = waiting
            self.write()

    def finish(self, state="done"):
        with self.lock:
            self.state = state
            self.current = {}
            self.write()
