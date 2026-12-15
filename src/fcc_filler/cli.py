"""Command line: start the filler through the browser-use CLI."""

import argparse
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from .course import (DEFAULT_SUPERBLOCK, build_steps, fetch_challenge, todo_entry, todo_indexes)

BOOT = """import json
import fcc_filler.harness as H
H.bind(globals())
from fcc_filler.runner import main
plan = json.load(open({plan}, encoding='utf-8')) if {plan} else None
main(start={start}, end={end}, log_path={log}, superblock={superblock}, mode={mode},
     plan=plan, resume={resume}, todo_path={todo}, checkpoint={checkpoint}, ai={ai})
"""


FILL_BOOT = """import json
import fcc_filler.harness as H
H.bind(globals())
from fcc_filler.runner import fill_plan
fill_plan(json.load(open({plan}, encoding='utf-8')), log_path={log}, superblock={superblock},
          checkpoint={checkpoint})
"""

DASH_BOOT = """import fcc_filler.harness as H
H.bind(globals())
from fcc_filler.course import build_steps
from fcc_filler.dashboard import report
report({superblock}, build_steps({superblock}))
"""

DEFAULT_LOG = os.path.join(os.path.expanduser("~"), "fcc-filler-progress.log")
DEFAULT_TODO = os.path.join(os.path.expanduser("~"), "fcc-filler-todo.json")


def package_root():
    return str(Path(__file__).resolve().parents[1])


def _abs(path):
    return os.path.abspath(path) if path else None


def build_boot(args):
    return BOOT.format(plan=repr(_abs(args.plan)), start=args.start, end=args.end,
                       log=repr(args.log), superblock=repr(args.superblock), mode=repr(args.mode),
                       resume=bool(args.resume), todo=repr(_abs(args.todo)),
                       checkpoint=not bool(args.no_checkpoint), ai=repr(args.ai))


def write_todo(superblock, out, delay=0.3):
    """Dump specs and starter code for labs and last steps (no browser needed)."""
    steps = build_steps(superblock)
    entries = {}
    for index in todo_indexes(steps):
        step = steps[index]
        try:
            entries["%s/%s" % (step["block"], step["slug"])] = todo_entry(index, step, fetch_challenge(step["url"]))
            print("fetched", index, step["slug"])
        except Exception as exc:  # noqa: BLE001 - keep going, report at the end
            print("FAILED", index, step["slug"], type(exc).__name__, str(exc)[:80], file=sys.stderr)
        time.sleep(delay)
    with open(out, "w", encoding="utf-8") as handle:
        json.dump(entries, handle, indent=2, ensure_ascii=False)
    print("wrote %d entries -> %s" % (len(entries), out))
    return 0


def main(argv=None):
    parser = argparse.ArgumentParser(
        prog="fcc-filler",
        description="Fill freeCodeCamp quizzes, workshop steps and labs with browser-use.")
    sub = parser.add_subparsers(dest="command", required=True)

    run = sub.add_parser("run", help="start the browser and fill steps")
    run.add_argument("--start", type=int, default=0, help="first step index (from 0)")
    run.add_argument("--end", type=int, default=None, help="stop before this step index")
    run.add_argument("--log", default=DEFAULT_LOG, help="progress log file")
    run.add_argument("--superblock", default=DEFAULT_SUPERBLOCK, help="superblock slug")
    run.add_argument("--mode", choices=["all", "quizzes", "workshops", "labs"], default="all",
                     help="all; quizzes (no code steps); workshops (no labs); labs (labs only)")
    run.add_argument("--plan", help="JSON of hand-written code: step index or 'block/slug' -> {file label: content}")
    run.add_argument("--resume", action="store_true", help="skip steps that already passed in earlier runs")
    run.add_argument("--todo", default=DEFAULT_TODO, help="where to write steps that need hand-written code")
    run.add_argument("--no-checkpoint", action="store_true",
                     help="do not check the dashboard after each block")
    run.add_argument("--ai", choices=["off", "api", "mcp"], default="off",
                     help="AI for labs and last steps: api = your ANTHROPIC_API_KEY, mcp = harness MCP client")
    run.add_argument("--dry-run", action="store_true", help="print the browser-use code and exit")

    start = sub.add_parser("start", help="open freeCodeCamp, start the dashboard, run the automation")
    start.add_argument("--browser", help="Chromium-based browser command (default: first one found)")
    start.add_argument("--port", type=int, default=8765, help="dashboard port")
    start.add_argument("--ai", choices=["off", "api", "mcp"], default="api")
    start.add_argument("--mode", choices=["all", "quizzes", "workshops", "labs"], default="all")
    start.add_argument("--superblock", default=DEFAULT_SUPERBLOCK)
    start.add_argument("--plan", help="optional hand-written plan JSON")
    start.add_argument("--resume", action="store_true")

    serve = sub.add_parser("serve", help="serve the dashboard only")
    serve.add_argument("--port", type=int, default=8765)

    sub.add_parser("mcp", help="run the harness MCP server (stdio)")

    fill = sub.add_parser("fill", help="fill given steps with hand-written code")
    fill.add_argument("--plan", required=True, help="JSON file: step index or 'block/slug' -> {file label: content}")
    fill.add_argument("--log", default=DEFAULT_LOG)
    fill.add_argument("--superblock", default=DEFAULT_SUPERBLOCK)
    fill.add_argument("--no-checkpoint", action="store_true",
                     help="do not check the dashboard after each block")
    fill.add_argument("--dry-run", action="store_true", help="print the browser-use code and exit")

    steps = sub.add_parser("steps", help="list the steps without opening a browser")
    steps.add_argument("--superblock", default=DEFAULT_SUPERBLOCK)
    steps.add_argument("--limit", type=int, default=10, help="0 lists everything")
    steps.add_argument("--block", help="only blocks whose name contains this text")
    steps.add_argument("--type", type=int, help="only this challengeType")

    dash = sub.add_parser("dashboard", help="check the course dashboard: which steps are passed, which are open")
    dash.add_argument("--superblock", default=DEFAULT_SUPERBLOCK)
    dash.add_argument("--dry-run", action="store_true", help="print the browser-use code and exit")

    todo = sub.add_parser("todo", help="export specs and starter code for labs and last steps (no browser)")
    todo.add_argument("--superblock", default=DEFAULT_SUPERBLOCK)
    todo.add_argument("--out", default=DEFAULT_TODO)

    args = parser.parse_args(argv)

    if args.command == "mcp":
        from .mcp_server import serve as serve_mcp
        serve_mcp()
        return 0

    if args.command == "serve":
        from .web import serve as serve_web
        serve_web(args.port)
        return 0

    if args.command == "start":
        return start_all(args)

    if args.command == "steps":
        shown = 0
        for index, step in enumerate(build_steps(args.superblock)):
            if args.block and args.block not in str(step["block"]):
                continue
            if args.type is not None and step["type"] != args.type:
                continue
            print(index, step["type"], step["block"], step["slug"])
            shown += 1
            if args.limit and shown >= args.limit:
                break
        return 0

    if args.command == "dashboard":
        code = DASH_BOOT.format(superblock=repr(args.superblock))
        if args.dry_run:
            print(code)
            return 0
        return run_browser_use(code)

    if args.command == "todo":
        return write_todo(args.superblock, args.out)

    if args.command == "fill":
        code = FILL_BOOT.format(plan=repr(_abs(args.plan)), log=repr(args.log),
                                superblock=repr(args.superblock),
                                checkpoint=not bool(args.no_checkpoint))
        if args.dry_run:
            print(code)
            return 0
        return run_browser_use(code)

    code = build_boot(args)
    if args.dry_run:
        print(code)
        return 0

    return run_browser_use(code)


BROWSERS = ("helium", "chromium", "chromium-browser", "google-chrome", "google-chrome-stable", "chrome")
BROWSER_PATHS = (r"C:\Program Files\imput\Helium\Application\chrome.exe",
                 r"C:\Program Files\Helium\Application\chrome.exe",
                 r"C:\Program Files\Google\Chrome\Application\chrome.exe",
                 r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe")


def find_browser():
    """First browser on PATH, or a Helium / Chrome install in its default folder."""
    for name in BROWSERS:
        found = shutil.which(name)
        if found:
            return found
    for path in BROWSER_PATHS:
        if os.path.exists(path):
            return path
    return None


def wait_port(port, seconds=25):
    import socket
    end = time.time() + seconds
    while time.time() < end:
        with socket.socket() as sock:
            sock.settimeout(0.5)
            if sock.connect_ex(("127.0.0.1", port)) == 0:
                return True
        time.sleep(0.5)
    return False


def start_all(args):
    """freeCodeCamp in the browser, dashboard on localhost, then the automation."""
    import webbrowser
    from .web import serve as serve_web

    exe = args.browser or find_browser()
    if not exe:
        print("no Chromium browser found. Use --browser <command>", file=sys.stderr)
        return 1
    if not wait_port(9222, 0.6):
        subprocess.Popen([exe, "--remote-debugging-port=9222", "https://www.freecodecamp.org/learn/" + args.superblock])
        if not wait_port(9222):
            print("browser did not open port 9222", file=sys.stderr)
            return 1
    os.environ["BU_CDP_URL"] = "http://127.0.0.1:9222"
    serve_web(args.port, background=True)
    webbrowser.open("http://127.0.0.1:%d" % args.port)
    print("sign in to freeCodeCamp in the browser window if you are not signed in.", flush=True)
    args.start, args.end, args.log, args.todo = 0, None, DEFAULT_LOG, DEFAULT_TODO
    args.no_checkpoint = False
    return run_browser_use(build_boot(args))


def run_browser_use(code):
    binary = shutil.which("browser-use")
    if not binary:
        print("browser-use is not installed. Run: uv tool install browser-use==1.0.12", file=sys.stderr)
        return 1
    env = dict(os.environ)
    env["PYTHONPATH"] = package_root() + os.pathsep + env.get("PYTHONPATH", "")
    return subprocess.run([binary], input=code, text=True, env=env, check=False).returncode


if __name__ == "__main__":
    raise SystemExit(main())
