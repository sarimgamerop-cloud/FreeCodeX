"""Step list for a freeCodeCamp superblock, plus helpers for reading challenge data."""

import html
import json
import re
import time
import urllib.request
from pathlib import Path

BASE = "https://www.freecodecamp.org"
DEFAULT_SUPERBLOCK = "front-end-development-libraries-v9"
CACHE_DIR = Path.home() / ".cache" / "fcc-filler"
CACHE_TTL = 24 * 3600
UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36"

# challengeType values (freeCodeCamp shared/config/challenge-types)
WORKSHOP = 0       # guided coding step
JS = 1
MODERN = 6
QUIZ_BLOCK = 8     # multiple-choice quiz block
VIDEO = 11
QUIZ = 19          # lecture step, often with quiz questions
DIALOGUE = 21
FILL_BLANK = 22
GENERIC = 24
LAB = 25           # open coding project: no reference code
JS_LAB = 26
PY_LAB = 27
REVIEW = 31        # review page

LAB_TYPES = (LAB, JS_LAB, PY_LAB)
READING_TYPES = (QUIZ_BLOCK, QUIZ, VIDEO, DIALOGUE, FILL_BLANK, GENERIC, REVIEW)

_STEP_RE = re.compile(r"^step-(\d+)$")
_MARKER_RE = re.compile(r"^.*--fcc-editable-region--.*(?:\r?\n|$)", re.M)
_TAG_RE = re.compile(r"<[^>]+>")


# ---------------------------------------------------------------- outline

def _parse(raw):
    data = json.loads(raw)
    return [node["challenge"] for node in data["result"]["data"]["allChallengeNode"]["nodes"]]


def _read_cache(cache):
    try:
        return _parse(cache.read_text(encoding="utf-8"))
    except (OSError, ValueError, KeyError, TypeError):
        return None


def fetch_outline(superblock=DEFAULT_SUPERBLOCK, timeout=30, refresh=False):
    """Return every challenge node of the superblock, from cache when possible."""
    cache = CACHE_DIR / ("%s.json" % superblock)
    if not refresh and cache.exists() and time.time() - cache.stat().st_mtime < CACHE_TTL:
        nodes = _read_cache(cache)
        if nodes is not None:
            return nodes

    url = "%s/page-data/learn/%s/page-data.json" % (BASE, superblock)
    request = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "application/json"})
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            raw = response.read().decode("utf-8")
        nodes = _parse(raw)
        CACHE_DIR.mkdir(parents=True, exist_ok=True)
        tmp = cache.with_suffix(".tmp")
        tmp.write_text(raw, encoding="utf-8")
        tmp.replace(cache)
        return nodes
    except Exception:
        stale = _read_cache(cache) if cache.exists() else None
        if stale is not None:
            return stale
        raise


def _order_block(nodes):
    """Put `step-N` slugs in numeric order. Any other block keeps the order it came in."""
    if len(nodes) > 1 and all(_STEP_RE.match(n.get("dashedName") or "") for n in nodes):
        return sorted(nodes, key=lambda n: int(_STEP_RE.match(n["dashedName"]).group(1)))
    return nodes


def _group_by_block(nodes):
    """Keep blocks together (in first-seen order) so 'next step' always means the same block."""
    order, groups = [], {}
    for node in nodes:
        block = node.get("block")
        if block not in groups:
            groups[block] = []
            order.append(block)
        groups[block].append(node)
    return [node for block in order for node in _order_block(groups[block])]


def _url(superblock, node):
    slug_path = (node.get("fields") or {}).get("slug")
    if slug_path:
        return BASE + (slug_path if slug_path.startswith("/") else "/" + slug_path)
    return "%s/learn/%s/%s/%s" % (BASE, superblock, node.get("block"), node.get("dashedName"))


def build_steps(superblock=DEFAULT_SUPERBLOCK, nodes=None):
    """Return an ordered list of steps: url, type, block, slug, title."""
    nodes = nodes if nodes is not None else fetch_outline(superblock)
    steps = []
    for node in _group_by_block(nodes):
        steps.append({
            "url": _url(superblock, node),
            "type": node.get("challengeType"),
            "block": node.get("block"),
            "slug": node.get("dashedName"),
            "title": node.get("title") or node.get("dashedName"),
        })
    return steps


def find_step(steps, key):
    """Resolve a plan key: a step index ('12') or 'block/slug'. Returns an index or None."""
    key = str(key).strip()
    if key.isdigit():
        index = int(key)
        return index if index < len(steps) else None
    for index, step in enumerate(steps):
        if "%s/%s" % (step["block"], step["slug"]) == key:
            return index
    return None


# ---------------------------------------------------------------- challenge data

def page_data_url(url):
    path = url.split("?")[0].rstrip("/").replace(BASE, "")
    return BASE + "/page-data" + path + "/page-data.json"


def fetch_challenge(url, timeout=30):
    """Fetch one challenge without a browser (used by the `todo` command)."""
    request = urllib.request.Request(page_data_url(url), headers={"User-Agent": UA, "Accept": "application/json"})
    with urllib.request.urlopen(request, timeout=timeout) as response:
        data = json.loads(response.read().decode("utf-8"))
    return data["result"]["data"]["challengeNode"]["challenge"]


def strip_html(text):
    return html.unescape(_TAG_RE.sub("", text or "")).strip()


def _files(raw):
    files = []
    for item in raw or []:
        if not isinstance(item, dict) or item.get("contents") is None:
            continue
        name, ext = item.get("name") or "", item.get("ext") or ""
        key = item.get("fileKey") or (name + ext)
        label = "%s.%s" % (name, ext) if name and ext else key
        files.append({"key": key, "label": label, "contents": _MARKER_RE.sub("", item["contents"])})
    return files


def challenge_files(challenge):
    """The editable files of a challenge: [{key, label, contents}]."""
    return _files((challenge or {}).get("challengeFiles"))


def solution_files(challenge):
    """Reference solution files, when the page data happens to ship them."""
    solutions = (challenge or {}).get("solutions") or []
    if solutions and isinstance(solutions[0], list):
        solutions = solutions[0]
    return _files(solutions)


def describe(index, step, challenge):
    tests = challenge.get("tests") or ((challenge.get("fields") or {}).get("tests")) or []
    return {
        "index": index,
        "url": step["url"],
        "title": step.get("title"),
        "type": step["type"],
        "description": strip_html(challenge.get("description")),
        "instructions": strip_html(challenge.get("instructions")),
        "tests": [{"text": strip_html(t.get("text") if isinstance(t, dict) else t),
                   "testString": t.get("testString") if isinstance(t, dict) else None} for t in tests],
    }


def todo_entry(index, step, challenge):
    """A plan skeleton entry: the starter files plus a `_spec` block (ignored when filling)."""
    entry = {f["label"]: f["contents"] for f in challenge_files(challenge)}
    entry["_spec"] = describe(index, step, challenge)
    return entry


def todo_indexes(steps):
    """Steps that can't be solved from a neighbour: labs and the last step of each coding block."""
    last, size = {}, {}
    for index, step in enumerate(steps):
        last[step["block"]] = index
        size[step["block"]] = size.get(step["block"], 0) + 1
    picks = []
    for index, step in enumerate(steps):
        if step["type"] in LAB_TYPES:
            picks.append(index)
        elif index == last[step["block"]] and size[step["block"]] > 1 and step["type"] not in READING_TYPES:
            picks.append(index)
    return picks
