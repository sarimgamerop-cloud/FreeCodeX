"""Browser actions for freeCodeCamp pages.

The functions here only run inside the browser-use CLI. browser-use injects
helpers (js, cdp, click_at_xy, type_text, goto_url, page_info, wait_for_load)
into the global namespace of the code piped to it. bind() copies them in.
"""

import json
import time

from .course import BASE, page_data_url

NORM = "const norm = s => (s||'').split(String.fromCharCode(160)).join(' ').replace(/\\s+/g, ' ').trim();"

_js = None
_cdp = None
_click_at_xy = None
_type_text = None
_goto_url = None
_page_info = None
_wait_for_load = None

HELPERS = ("js", "cdp", "click_at_xy", "type_text", "goto_url", "page_info", "wait_for_load")


def bind(env):
    """Copy the browser-use helpers from the caller's globals."""
    global _js, _cdp, _click_at_xy, _type_text, _goto_url, _page_info, _wait_for_load
    missing = [name for name in HELPERS if name not in env]
    if missing:
        raise RuntimeError(
            "This package must run through 'browser-use'. Missing helpers: " + ", ".join(missing)
        )
    _js = env["js"]
    _cdp = env["cdp"]
    _click_at_xy = env["click_at_xy"]
    _type_text = env["type_text"]
    _goto_url = env["goto_url"]
    _page_info = env["page_info"]
    _wait_for_load = env["wait_for_load"]


def js(expression):
    return _js(expression)


def cdp(method, **params):
    return _cdp(method, **params)


def goto_url(url):
    return _goto_url(url)


def page_info():
    return _page_info()


def wait_for_load():
    return _wait_for_load()


def click_at_xy(x, y):
    return _click_at_xy(x, y)


def type_text(text):
    return _type_text(text)


_MOD = None


def shortcut_modifier():
    """Ctrl (2) everywhere except macOS, where the editor wants Cmd (4)."""
    global _MOD
    if _MOD is None:
        _MOD = 4 if js("/Mac|iPhone|iPad/.test(navigator.platform)") else 2
    return _MOD


def press(key, code, vk, modifiers=0):
    cdp("Input.dispatchKeyEvent", type="rawKeyDown", modifiers=modifiers, key=key,
        code=code, windowsVirtualKeyCode=vk, nativeVirtualKeyCode=vk)
    cdp("Input.dispatchKeyEvent", type="keyUp", modifiers=modifiers, key=key,
        code=code, windowsVirtualKeyCode=vk, nativeVirtualKeyCode=vk)


def prepare():
    """Focus emulation and clipboard rights: both are needed to fill the editor."""
    cdp("Emulation.setFocusEmulationEnabled", enabled=True)
    cdp("Browser.grantPermissions", origin=BASE,
        permissions=["clipboardReadWrite", "clipboardSanitizedWrite"])
    if not str(_current_url() or "").startswith(BASE):
        goto_url(BASE + "/learn")
        wait_for_load()
        time.sleep(1.5)


def _current_url():
    try:
        return page_info()["url"]
    except Exception:  # noqa: BLE001 - no page info means "unknown"
        return None


def signed_out():
    """True when the page shows a Sign in button: progress would not be saved."""
    return bool(js("""(() => [...document.querySelectorAll('a,button')]
      .some(x => /^\\s*sign in\\s*$/i.test(x.innerText||'')))()"""))


def challenge(url):
    """Return the challenge object for a step, from the page-data JSON."""
    path = url.split("?")[0].rstrip("/")
    if "/learn/" not in path:
        return None
    pd = page_data_url(path)
    try:
        data = js("fetch('%s').then(r => r.json())" % pd)
        return data["result"]["data"]["challengeNode"]["challenge"]
    except Exception as exc:  # noqa: BLE001 - network and shape errors both mean "no data"
        print("  ! challenge fetch failed:", str(exc)[:80])
        return None


CLEAR_OVERLAYS = """(() => {
  const notes = /advertisement|Become a Supporter|donation|preview of what you will build|Ask me later/i;
  let removed = 0;
  for (const e of [...document.querySelectorAll('div,section,aside,[role=dialog]')]) {
    const s = getComputedStyle(e);
    const r = e.getBoundingClientRect();
    const big = r.width > innerWidth * 0.5 && r.height > innerHeight * 0.5;
    const overlay = s.position === 'fixed' || s.position === 'absolute';
    const classy = /donation-modal|inset-0/.test(String(e.className));
    if (big && (overlay || classy) && notes.test(e.innerText || '')) { e.remove(); removed++; }
  }
  for (const e of document.querySelectorAll('.donation-modal')) { e.remove(); removed++; }
  document.querySelectorAll('[inert]').forEach(x => x.removeAttribute('inert'));
  return removed;
})()"""


def clear_dialog():
    """Accept a beforeunload or alert box, which otherwise freezes the page."""
    try:
        cdp("Page.handleJavaScriptDialog", accept=True)
        time.sleep(0.3)
        return True
    except Exception:  # noqa: BLE001 - no dialog open is the normal case
        return False


def dismiss_popups():
    """Remove the donation and preview pop-ups. Their close button shows only after
    ~20 s, so the overlays are deleted and the page is made clickable again."""
    clear_dialog()
    for _ in range(2):
        spot = js("""(() => {
          const b = [...document.querySelectorAll('button')].find(x => /Ask me later/i.test(x.innerText || ''));
          if (!b) return null;
          const q = b.getBoundingClientRect();
          return [q.left + q.width / 2, q.top + q.height / 2];
        })()""")
        if isinstance(spot, list):
            click_at_xy(float(spot[0]), float(spot[1]))
            time.sleep(1.0)
        js(CLEAR_OVERLAYS)
        time.sleep(0.3)
    return True


def dismiss_welcome():
    for _ in range(3):
        present = js("""(() => [...document.querySelectorAll('button')]
          .some(b => (b.innerText||'').trim() === 'Start coding!'))()""")
        if not present:
            return True
        click_button("^Start coding!$", 1.2)
    return True


def click_button(pattern, wait=1.5):
    dismiss_popups()
    clicked = js("""(() => {
      const re = new RegExp(%s, 'i');
      const b = [...document.querySelectorAll('button')].find(x => re.test((x.innerText||'').trim()));
      if (!b) return false;
      b.click();
      return true;
    })()""" % json.dumps(pattern))
    if not clicked:
        return False
    time.sleep(wait)
    return True


def wait_editor(timeout=6):
    """Wait for the code editor to mount."""
    for _ in range(int(timeout * 2)):
        if js("document.querySelectorAll('.monaco-editor').length") > 0:
            return True
        time.sleep(0.5)
    return False


def ensure_editor(timeout=6):
    if wait_editor(timeout):
        return True
    goto_url(page_info()["url"])
    wait_for_load()
    return wait_editor(10)


def read_clipboard():
    return js("navigator.clipboard.readText().then(t => t, e => 'err:' + e.message)")


def _same(a, b):
    clean = lambda s: "".join((s or "").replace("\u00a0", " ").split())
    return clean(a) == clean(b) and clean(a) != ""


def select_file_tab(label):
    """Multi-file steps show one file at a time: click the tab named `label`."""
    spot = js("""(() => {
      const want = %s.toLowerCase();
      const name = x => (x.innerText || '').split(String.fromCharCode(10))[0].trim().toLowerCase();
      const tab = [...document.querySelectorAll('button, [role=tab]')]
        .find(x => name(x) === want || name(x) === want + ' editor');
      if (!tab) return 'none';
      if (tab.getAttribute('aria-expanded') !== 'false' || tab.getAttribute('aria-selected') === 'true') return 'active';
      const q = tab.getBoundingClientRect();
      return [q.left + q.width/2, q.top + q.height/2];
    })()""" % json.dumps(label))
    if isinstance(spot, list):
        click_at_xy(float(spot[0]), float(spot[1]))
        time.sleep(0.6)
        return True
    return spot == "active"


FIND_PANE = """(() => {
  const label = %s;
  const eds = [...document.querySelectorAll('.monaco-editor')].filter(e => {
    const r = e.getBoundingClientRect(); return r.width > 20 && r.height > 20; });
  if (!eds.length) return null;
  const point = e => { const r = e.getBoundingClientRect();
    return [r.left + Math.min(160, r.width / 2), r.top + Math.min(60, r.height / 3)]; };
  if (eds.length === 1) return point(eds[0]);
  if (label) {
    const head = [...document.querySelectorAll('div,span,p,h3,label')]
      .find(e => (e.innerText || '').trim() === label && !e.querySelector('.monaco-editor'));
    if (head) {
      const h = head.getBoundingClientRect();
      const near = eds.map(e => [e, e.getBoundingClientRect()])
        .filter(([, r]) => Math.abs(r.left - h.left) < 40 && r.top >= h.top - 4)
        .sort((a, b) => a[1].top - b[1].top);
      if (near.length) return point(near[0][0]);
    }
  }
  const wantP = norm(%s).slice(0, 25);
  const curP = norm(%s).slice(0, 25);
  for (const e of eds) {
    const t = norm((e.querySelector('.view-lines') || {}).textContent || '');
    if ((curP && t.indexOf(curP) >= 0) || (wantP && t.indexOf(wantP) >= 0)) return point(e);
  }
  return point(eds[0]);
})()"""


def set_file(code, current="", label=None):
    """Replace the whole file in the code editor.

    The text is pasted from the clipboard. Typing it would trip the editor's
    automatic bracket closing and corrupt the code. Several editors can be open
    at once, so the pane under the file-name header is used, and the result is
    read back from the clipboard.
    """
    dismiss_popups()
    if not ensure_editor():
        return False
    if label:
        select_file_tab(label)
    want = code.replace("\u00a0", " ")
    cur = (current or "").replace("\u00a0", " ")
    spot = js(FIND_PANE % (json.dumps(label or ""), json.dumps(want), json.dumps(cur)))
    if not spot:
        return False
    copied = js("navigator.clipboard.writeText(%s).then(() => 'ok', e => 'err')" % json.dumps(code))
    if copied != "ok":
        return False
    mod = shortcut_modifier()
    for attempt in range(3):
        click_at_xy(float(spot[0]), float(spot[1]))
        time.sleep(0.35)
        press("a", "KeyA", 65, mod)
        time.sleep(0.25)
        press("v", "KeyV", 86, mod)
        time.sleep(0.9)
        got = _copy_all()
        if _same(got, want) or (not want.strip() and not str(got).strip()):
            return True
        if attempt < 2:
            js("navigator.clipboard.writeText(%s).then(() => 'ok', e => 'err')" % json.dumps(code))
    return False


def _copy_all():
    mod = shortcut_modifier()
    press("a", "KeyA", 65, mod)
    time.sleep(0.2)
    press("c", "KeyC", 67, mod)
    time.sleep(0.4)
    return read_clipboard()


CLICK_IDS = """(() => { const out = [];
  %s.forEach(id => { const e = document.getElementById(id); if (e) { e.click(); out.push(id); } });
  return out; })()"""


def answer_quiz(ch):
    """Tick the correct radio for every question, then check the answers.

    Returns (questions expected, radios actually clicked) so a partial fill is not
    reported as a success. Paged quizzes are handled by clicking 'Next' between rounds.
    """
    dismiss_popups()
    questions = ch.get("questions") or []
    wanted = []
    for index, question in enumerate(questions):
        solution = question.get("solution")
        if isinstance(solution, int) and solution >= 1:
            wanted.append("mc-question-%d-answer-%d" % (index, solution - 1))
    clicked = set()
    for _ in range(len(questions) + 1):
        todo = [i for i in wanted if i not in clicked]
        clicked.update(js(CLICK_IDS % json.dumps(todo)) or [])
        if len(clicked) >= len(wanted):
            break
        if not click_button("^(Next|Next question|Continue)$", 0.8):
            break
    time.sleep(0.8)
    if not click_button("^Check your answer$", 2.0):
        if click_button("Finish( the)? quiz", 1.5):
            click_button("^(Finish quiz|Finish|Yes|Confirm)$", 1.5)
    return len(questions), len(clicked)


SUBMIT_PATTERNS = ("Submit and go to next challenge", "Submit and continue", "^Submit$",
                   "Go to next challenge", "^Next$")


def wait_url_change(before, timeout=8.0):
    """Wait for the page to move on. freeCodeCamp saves the step in the background,
    and leaving the page too early can drop that request."""
    end = time.time() + timeout
    while time.time() < end:
        now = _current_url()
        if now and now != before:
            time.sleep(0.8)
            return True
        time.sleep(0.4)
    return False


def submit():
    before = _current_url()
    for pattern in SUBMIT_PATTERNS:
        if click_button(pattern, 0.6):
            wait_url_change(before)
            return pattern
    return None


PASS_JS = """(() => {
  const t = document.body.innerText || '';
  const i = t.lastIndexOf('// running tests');
  if (/passes/i.test(i >= 0 ? t.slice(i) : t)) return true;
  return [...document.querySelectorAll('button')]
    .some(b => /^Submit and (go to next challenge|continue)/i.test((b.innerText||'').trim()));
})()"""


def step_passes():
    """True after a check that passed. Only the test output (after the last
    '// running tests') is searched, so lesson text containing 'passes' can't fool it."""
    return bool(js(PASS_JS))


def check_errors():
    body = str(js("(document.body.innerText||'')"))
    marker = body.lower().rfind("// running tests")
    if marker >= 0:
        lines = [line.strip() for line in body[marker:].split("\n") if line.strip()]
        return lines[:6]
    return [line.strip() for line in body.split("\n") if "should" in line.lower()][:3]
