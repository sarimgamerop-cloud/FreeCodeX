"""Check the course dashboard: which steps are passed and which are open.

The site keeps the passed list in the session user object. Each step page has a
challenge id, so a step is passed when its id is in that list. Lecture pages
ship no page-data, so they cannot be checked this way; they are reported apart.
"""

import json
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor

from . import harness as H
from .course import CACHE_DIR, UA, page_data_url

USER_API = "https://api.freecodecamp.org/user/session-user"
MAP_URL = "https://www.freecodecamp.org/learn/%s"

UI_JS = """(() => {
  const t = document.body.innerText || '';
  const m = t.match(/([0-9]+) of ([0-9]+) steps complete/);
  const cert = [...document.querySelectorAll('a,button')]
    .map(e => (e.innerText || '').replace(/\\s+/g, ' ').trim())
    .find(x => /claim (your )?certification|view certification|claim certification/i.test(x));
  return JSON.stringify({ header: m ? m[0] : '', cert: cert || '' });
})()"""

SESSION = """(async () => {
  const r = await fetch(%s, { credentials: 'include' });
  if (!r.ok) return 'ERR ' + r.status;
  const j = await r.json();
  const user = j.user || {};
  const name = Object.keys(user)[0];
  const data = user[name] || {};
  const done = (data.completedChallenges || []).map(c => c.id);
  return JSON.stringify({ user: name, count: done.length, ids: done });
})()""" % json.dumps(USER_API)


def session():
    """Return {'user': name, 'count': n, 'ids': [...]} from the open tab."""
    raw = H.js(SESSION)
    if isinstance(raw, dict):
        return raw
    if not raw or str(raw).startswith("ERR"):
        raise RuntimeError("cannot read the session user: %s" % raw)
    return json.loads(raw)


def cache_path(superblock, step):
    return CACHE_DIR / "page-data" / superblock / ("%s__%s.json" % (step["block"], step["slug"]))


def fetch_challenge_id(superblock, step):
    """Return the challenge id of one step, from the cache or from the site."""
    path = cache_path(superblock, step)
    if path.exists():
        try:
            return json.loads(path.read_text(encoding="utf-8")).get("id")
        except ValueError:
            pass
    record = {"id": None, "title": step.get("title")}
    request = urllib.request.Request(page_data_url(step["url"]), headers={"User-Agent": UA})
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            data = json.loads(response.read().decode("utf-8"))
        node = (((data.get("result") or {}).get("data") or {}).get("challengeNode") or {})
        challenge = node.get("challenge") or {}
        record = {"id": challenge.get("id"), "title": challenge.get("title")}
    except Exception:  # noqa: BLE001 - a missing page must not stop the check
        pass
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(record), encoding="utf-8")
    return record["id"]


def challenge_ids(superblock, steps, workers=8):
    with ThreadPoolExecutor(max_workers=workers) as pool:
        return list(pool.map(lambda s: fetch_challenge_id(superblock, s), steps))


def ui_state(superblock, settle=2.0):
    """Read the dashboard header and the certification button, if it is shown."""
    H.goto_url(MAP_URL % superblock)
    H.wait_for_load()
    time.sleep(settle)
    H.dismiss_popups()
    raw = H.js(UI_JS)
    if isinstance(raw, dict):
        return raw
    try:
        return json.loads(raw or "{}")
    except ValueError:
        return {"header": "", "cert": ""}


def checkpoint(superblock, steps, log=print, block=None):
    """Print the dashboard state after a block: done, open, and the certification button.

    Returns (passed count, open step indexes, ui state).
    """
    user = session()
    ids = set(user["ids"])
    step_ids = challenge_ids(superblock, steps)
    open_indexes = [i for i, sid in enumerate(step_ids) if sid and sid not in ids]
    passed = sum(1 for sid in step_ids if sid and sid in ids)
    no_id = sum(1 for sid in step_ids if not sid)
    state = ui_state(superblock)
    log(
        "CHECKPOINT %s | %s | passed %d ids, open %d, no-id %d | certification: %s"
        % (
            block or "course",
            state.get("header") or "header not found",
            passed,
            len(open_indexes),
            no_id,
            state.get("cert") or "button not shown",
        )
    )
    return passed, open_indexes, state


def report(superblock, steps):
    """Print the dashboard state and return (passed count, open step indexes)."""
    started = time.time()
    user = session()
    ids = set(user["ids"])
    step_ids = challenge_ids(superblock, steps)
    open_steps, no_id = [], []
    for index, step in enumerate(steps):
        if step_ids[index] is None:
            no_id.append(index)
        elif step_ids[index] not in ids:
            open_steps.append(index)
    done = len(steps) - len(open_steps) - len(no_id)
    state = ui_state(superblock)
    print(
        "dashboard: %d of %d steps passed, %d open, %d without a page id "
        "(user %s, %d passed ids, %.1fs)"
        % (done, len(steps), len(open_steps), len(no_id), user["user"], user["count"], time.time() - started)
    )
    print("  site says: %s | certification: %s"
          % (state.get("header") or "header not found", state.get("cert") or "button not shown"))
    for index in open_steps:
        print("  open %3d %s" % (index, steps[index]["url"].split("/learn/")[-1]))
    return done, open_steps
