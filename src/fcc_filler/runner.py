"""Main loop: fill quizzes, workshop steps and labs, then submit each step."""

import json
import os
import time

from . import harness as H
from . import ai as ai_mod
from .course import (CACHE_DIR, DEFAULT_SUPERBLOCK, FILL_BLANK, LAB_TYPES, WORKSHOP, build_steps,
                     challenge_files, find_step, solution_files, todo_entry)
from .status import Status, kind_name

DEFAULT_LOG = os.path.join(os.path.expanduser("~"), "fcc-filler-progress.log")
DEFAULT_TODO = os.path.join(os.path.expanduser("~"), "fcc-filler-todo.json")

PASS, FAIL, PARTIAL = "PASS", "FAIL", "PARTIAL"
NEEDS_CODE, NO_DATA, NO_SUBMIT = "NEEDS-CODE", "NO-DATA", "NO-SUBMIT"
SKIP, ERROR, UNSUPPORTED = "SKIP", "ERROR", "UNSUPPORTED"

# which kinds of step each --mode works on ("other" = lectures, reviews, videos)
MODES = {
    "all": {"quiz", "code", "lab", "other"},
    "quizzes": {"quiz", "other"},
    "workshops": {"quiz", "code", "other"},
    "labs": {"lab"},
}


class Log:
    def __init__(self, path, live=None):
        self.path = path
        self.file = open(path, "a", encoding="utf-8", buffering=1)
        self.counts = {}
        self.live = live  # Status object feeding the dashboard, or None

    def __call__(self, *parts):
        message = " ".join(str(part) for part in parts)
        print(message, flush=True)
        self.file.write(message + "\n")
        if self.live:
            self.live.event(message)

    def close(self):
        self.file.close()

    def status(self, index, status, slug, *detail):
        self.counts[status] = self.counts.get(status, 0) + 1
        if self.live:
            self.live.step(index, status, slug, " ".join(str(d) for d in detail))
        self(index, status, slug, *detail)


class Progress:
    """Steps that passed, remembered across runs so --resume can skip them."""

    def __init__(self, superblock):
        self.path = CACHE_DIR / ("%s.done.json" % superblock)
        try:
            self.done = set(json.loads(self.path.read_text(encoding="utf-8")))
        except (OSError, ValueError):
            self.done = set()

    @staticmethod
    def key(step):
        return "%s/%s" % (step["block"], step["slug"])

    def is_done(self, step):
        return self.key(step) in self.done

    def mark(self, step):
        self.done.add(self.key(step))
        try:
            self.path.parent.mkdir(parents=True, exist_ok=True)
            self.path.write_text(json.dumps(sorted(self.done)), encoding="utf-8")
        except OSError:
            pass


def kind_of(step, challenge):
    """quiz | lab | code | other, decided from the step's own data, not only its type number."""
    if challenge.get("questions"):
        return "quiz"
    if step["type"] in LAB_TYPES:
        return "lab"
    if challenge_files(challenge):
        return "code"
    return "other"


class Run:
    def __init__(self, steps, log, mode="all", plan=None, progress=None, resume=False,
                 wait=1.3, todo_path=None, checkpoint=None, superblock=DEFAULT_SUPERBLOCK,
                 window=None, sweep=False, agent=None):
        self.steps = steps
        self.log = log
        self.mode = mode
        self.plan = plan or {}
        self.progress = progress or Progress("default")
        self.resume = resume
        self.wait = wait
        self.todo_path = todo_path or DEFAULT_TODO
        self.checkpoint = checkpoint
        self.superblock = superblock
        self.window = window
        self.sweep = sweep
        self.agent = agent
        self.history = {}  # block -> step log: instructions and final code of the steps that passed
        self.cache = {}
        self.todo = {}
        self.attempts = {}
        self.repairing = False
        self.block_last = {}
        for index, step in enumerate(steps):
            self.block_last[step["block"]] = index

    # -- data -------------------------------------------------------------

    def data(self, step):
        url = step["url"]
        if url not in self.cache:
            challenge = H.challenge(url)
            if not challenge:
                return None
            self.cache[url] = challenge
        return self.cache[url]

    def plan_for(self, index, step):
        for key in (str(index), "%s/%s" % (step["block"], step["slug"])):
            if key in self.plan:
                return self.plan[key]
        return None

    # -- browser ----------------------------------------------------------

    def open_step(self, url, wait=None):
        H.clear_dialog()
        H.goto_url(url)
        H.wait_for_load()
        time.sleep(wait or self.wait)
        H.dismiss_popups()
        H.dismiss_welcome()

    # -- one step ---------------------------------------------------------

    def run_step(self, index, force=False):
        step = self.steps[index]
        slug = step["slug"]
        if self.resume and not force and self.progress.is_done(step):
            self.log.status(index, SKIP, slug, "already done")
            self.block_check(index, step)
            return
        challenge = self.data(step)
        if not challenge:
            self.log.status(index, NO_DATA, slug)
            return
        kind = kind_of(step, challenge)
        if self.log.live:
            self.log.live.begin(index, step, kind_name(step["type"]) if kind != "quiz" else "mcq")
        if not force and kind not in MODES[self.mode]:
            self.log.status(index, SKIP, slug, kind, "(mode %s)" % self.mode)
            return

        self.open_step(step["url"])
        if kind in ("code", "lab"):
            time.sleep(1.0)  # editors on code and lab pages take a moment to mount
        if kind == "quiz":
            self.do_quiz(index, step, challenge)
        elif kind in ("code", "lab"):
            self.do_code(index, step, challenge, kind)
        else:
            self.do_other(index, step, challenge)
        self.cache.pop(step["url"], None)
        self.block_check(index, step)

    # -- dashboard check and repair ---------------------------------------

    def block_check(self, index, step):
        """At the last step of a block, check the dashboard and repair (also when skipped)."""
        if (self.checkpoint and not self.repairing and self.progress.is_done(step)
                and self.block_last.get(step["block"]) == index):
            self.check_and_repair(step["block"])

    def needs_code(self, index, step):
        """True when no code can be produced without a person: a lab or a last step."""
        if self.plan_for(index, step):
            return False
        if self.agent and self.agent.ready():
            return False
        if step["type"] in LAB_TYPES:
            return True
        return step["type"] == WORKSHOP and self.block_last.get(step["block"]) == index

    def in_mode(self, step):
        if self.mode == "all":
            return True
        if self.mode == "labs":
            return step["type"] in LAB_TYPES
        return step["type"] not in LAB_TYPES

    def repair(self, open_indexes, block=None):
        """Try the open steps again. Returns how many now pass."""
        if block is None and self.window:
            low, high = self.window
            targets = [i for i in open_indexes if low <= i < high]
        else:
            targets = [i for i in open_indexes
                       if block is None or self.steps[i]["block"] == block]
        if not targets:
            return 0
        self.log("  REPAIR", len(targets), "open step(s)")
        fixed = 0
        self.repairing = True
        try:
            for index in targets:
                step = self.steps[index]
                if self.attempts.get(index, 0) >= 2:
                    self.log("  REPAIR-SKIP", index, step["slug"], "tried twice already")
                    continue
                if not self.in_mode(step):
                    continue
                if self.needs_code(index, step):
                    self.log("  REPAIR-SKIP", index, step["slug"], "needs hand-written code")
                    continue
                self.attempts[index] = self.attempts.get(index, 0) + 1
                self.log("  REPAIR", index, step["slug"])
                try:
                    self.run_step(index, force=True)
                except Exception as exc:  # noqa: BLE001 - one bad step must not stop the repair
                    self.log.status(index, ERROR, step["slug"], type(exc).__name__, str(exc)[:90])
                if self.progress.is_done(step):
                    fixed += 1
        finally:
            self.repairing = False
        return fixed

    def check_and_repair(self, block=None):
        """Read the dashboard, fix what is open, then read it again."""
        try:
            passed, open_indexes, state = self.checkpoint(block)
        except Exception as exc:  # noqa: BLE001 - a failed check must not stop the run
            self.log("  CHECKPOINT-FAIL", type(exc).__name__, str(exc)[:90])
            return
        fixed = self.repair(open_indexes, block)
        if not fixed:
            return
        self.log("  REPAIRED", fixed, "step(s)")
        try:
            self.checkpoint(block)
        except Exception as exc:  # noqa: BLE001 - the repair is done either way
            self.log("  CHECKPOINT-FAIL", type(exc).__name__, str(exc)[:90])

    def do_quiz(self, index, step, challenge):
        expected, clicked = H.answer_quiz(challenge)
        result = H.submit()
        detail = ("%d/%d" % (clicked, expected), result)
        if clicked < expected:
            self.log.status(index, PARTIAL, step["slug"], "quiz", *detail)
        elif not result:
            self.log.status(index, NO_SUBMIT, step["slug"], "quiz", *detail)
        else:
            self.log.status(index, PASS, step["slug"], "quiz", *detail)
            self.progress.mark(step)

    def do_other(self, index, step, challenge):
        if step["type"] == FILL_BLANK or challenge.get("fillInTheBlank"):
            self.log.status(index, UNSUPPORTED, step["slug"], "fill-in-the-blank")
            return
        result = H.submit()
        if result:
            self.log.status(index, PASS, step["slug"], "other", step["type"], result)
            self.progress.mark(step)
        else:
            self.log.status(index, NO_SUBMIT, step["slug"], "other", step["type"])

    # -- code steps and labs ----------------------------------------------

    def find_answer(self, index, step, challenge):
        """Return (files, source), or (None, reason) when no answer is known.

        Sources, in order: the plan file, reference solutions shipped in the page data,
        and the starting code of the next step of the same block (which is this step's answer).
        """
        planned = self.plan_for(index, step)
        if planned:
            files = [{"key": label.replace(".", ""), "label": label, "contents": content}
                     for label, content in planned.items() if not label.startswith("_")]
            return files, "plan"
        solved = solution_files(challenge)
        if solved:
            return solved, "solutions"
        if step["type"] in LAB_TYPES:
            return self.ask_agent(index, step, challenge, "lab: no reference code")
        following = self.steps[index + 1] if index + 1 < len(self.steps) else None
        if not following or following["block"] != step["block"]:
            return self.ask_agent(index, step, challenge, "last step of its block")
        next_challenge = self.data(following)
        if not next_challenge:
            return None, "next step data missing"
        files = challenge_files(next_challenge)
        if not files:
            return None, "next step has no code"
        return files, "next-step"

    # -- AI ---------------------------------------------------------------

    def ask_agent(self, index, step, challenge, reason, errors=None):
        """Labs and last steps: ask the agent. The task carries the step log of the block."""
        if not (self.agent and self.agent.ready()):
            return None, reason
        entry = todo_entry(index, step, challenge)
        last = step["type"] == WORKSHOP
        spec = {"block": step["block"], "slug": step["slug"], "index": index,
                "kind": "lab" if step["type"] in LAB_TYPES else "workshop", "last_step": last}
        task = ai_mod.build_task(spec, entry, self.history.get(step["block"], []) if last else [], errors)
        self.log("  AI-ASK", task["id"], "step log: %d step(s)" % len(task["step_log"]))
        files = self.agent.solve(task)
        if not files:
            return None, reason + " (agent gave no code)"
        self.log("  AI-GOT", task["id"], ", ".join(sorted(files)))
        return [{"key": label.replace(".", ""), "label": label, "contents": content}
                for label, content in files.items()], "ai"

    def remember(self, step, challenge, answer):
        """Add a passed code step to the step log of its block."""
        meta = todo_entry(0, step, challenge).get("_spec", {})
        self.history.setdefault(step["block"], []).append({
            "slug": step["slug"], "instructions": meta.get("instructions"),
            "files": {item["label"]: item["contents"] for item in answer}})

    def do_code(self, index, step, challenge, kind):
        slug = step["slug"]
        answer, source = self.find_answer(index, step, challenge)
        if not answer:
            self.log.status(index, NEEDS_CODE, slug, kind, "(%s)" % source)
            self.todo["%s/%s" % (step["block"], slug)] = todo_entry(index, step, challenge)
            return

        seed = {f["key"]: f["contents"] for f in challenge_files(challenge)}
        for attempt in range(2):
            # saved code from an earlier attempt can differ from the seed: on a retry set everything
            force = attempt > 0 or source == "plan"
            for item in answer:
                if not force and seed.get(item["key"]) == item["contents"]:
                    continue
                if not H.set_file(item["contents"], seed.get(item["key"], ""), item["label"]):
                    time.sleep(1.5)
                    if not H.set_file(item["contents"], seed.get(item["key"], ""), item["label"]):
                        self.log("  SET-FAIL", item["label"])
            if H.click_button("Check Your Code", 0.8):
                # Tests can take longer than a fixed pause (async React tests,
                # prepTestComponent, images). Poll until they finish instead of
                # mistaking a still-running check for a failed one.
                deadline = time.time() + 12.0
                while time.time() < deadline and not H.step_passes():
                    time.sleep(0.4)
            if H.step_passes():
                result = H.submit()
                if result:
                    self.log.status(index, PASS, slug, kind, source, result)
                    self.progress.mark(step)
                    self.remember(step, challenge, answer)
                else:
                    self.log.status(index, NO_SUBMIT, slug, kind, source)
                return
            if attempt == 0:
                if source == "ai":  # self-repair: show the agent what the tests said
                    fixed, _ = self.ask_agent(index, step, challenge, "retry", H.check_errors())
                    if fixed:
                        answer = fixed
                self.open_step(step["url"], 1.5)
        self.log.status(index, FAIL, slug, kind, source, json.dumps(H.check_errors()))

    # -- end of run -------------------------------------------------------

    def finish(self):
        if self.todo:
            with open(self.todo_path, "w", encoding="utf-8") as handle:
                json.dump(self.todo, handle, indent=2, ensure_ascii=False)
            self.log("%d step(s) need hand-written code -> %s" % (len(self.todo), self.todo_path))
            self.log("  fill them in, then: fcc-filler run --plan <file> --resume")
        summary = ", ".join("%s=%d" % kv for kv in sorted(self.log.counts.items()))
        self.log("=== summary:", summary or "nothing ran", "===")
        if self.checkpoint:
            if self.sweep:
                self.check_and_repair(None)
            else:
                try:
                    self.checkpoint(None)
                except Exception as exc:  # noqa: BLE001 - the run is over either way
                    self.log("  CHECKPOINT-FAIL", type(exc).__name__, str(exc)[:90])


def make_live(steps, superblock, ai_backend):
    live = Status(steps=steps, superblock=superblock, ai_backend=ai_backend)
    return live


def make_agent(backend, live=None, log=print):
    if backend in (None, "off"):
        return None
    note = live.ai_note if live else None
    agent = ai_mod.Agent(backend, note=note, log=log)
    if not agent.ready():
        log("! AI is on but ANTHROPIC_API_KEY is not set: labs and last steps will be skipped")
    return agent


def fill_plan(plan, log_path=None, wait=1.3, superblock=DEFAULT_SUPERBLOCK, checkpoint=True):
    """Fill given steps with hand-written code.

    plan maps a step index (or "block/slug") to a dict of file label -> full file content.
    """
    from .dashboard import checkpoint as dashboard_checkpoint

    log = Log(log_path or DEFAULT_LOG)
    steps = build_steps(superblock)
    check = (lambda block: dashboard_checkpoint(superblock, steps, log, block)) if checkpoint else None
    run = Run(steps, log, mode="all", plan=plan, progress=Progress(superblock), wait=wait,
              checkpoint=check, superblock=superblock)
    H.prepare()
    for key in plan:
        index = find_step(steps, key)
        if index is None:
            log("UNKNOWN-STEP", key)
            continue
        try:
            run.run_step(index, force=True)
        except Exception as exc:  # noqa: BLE001 - one bad step must not stop the run
            log.status(index, ERROR, steps[index]["slug"], type(exc).__name__, str(exc)[:110])
    log("=== fill end ===")
    log.close()


def main(start=0, end=None, log_path=None, superblock=DEFAULT_SUPERBLOCK, mode="all",
         plan=None, resume=False, todo_path=None, checkpoint=True, ai="off"):
    from .dashboard import checkpoint as dashboard_checkpoint

    steps = build_steps(superblock)
    end = len(steps) if end is None else min(end, len(steps))
    live = make_live(steps, superblock, ai)
    log = Log(log_path or DEFAULT_LOG, live=live)
    agent = make_agent(ai, live, log)
    check = (lambda block: dashboard_checkpoint(superblock, steps, log, block)) if checkpoint else None
    run = Run(steps, log, mode=mode, plan=plan, progress=Progress(superblock),
              resume=resume, todo_path=todo_path, checkpoint=check, superblock=superblock,
              window=(start, end), sweep=(end == len(steps)), agent=agent)
    H.prepare()
    if H.signed_out():
        log("! WARNING: the page shows 'Sign in'. Progress is not saved while signed out.")
    log("=== run", start, "->", end, "of", len(steps), "mode", mode, "===")
    for index in range(start, end):
        try:
            run.run_step(index)
        except Exception as exc:  # noqa: BLE001 - one bad step must not stop the run
            log.status(index, ERROR, steps[index]["slug"], type(exc).__name__, str(exc)[:110])
    run.finish()
    live.finish()
    log.close()
