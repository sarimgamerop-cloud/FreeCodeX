# fcc-filler-app

A native Rust desktop app for the `fcc-filler` Python engine.

A native Rust desktop app for the `fcc-filler` Python engine, with a dark green glass
look, round buttons and a guided flow:

1. **Splash** while the app starts.
2. **Dependencies** are checked live, each line gets a tick as it passes: Python 3.11+,
   `browser-use`, the engine sources, a Chromium browser, the MCP endpoint and a
   connection to freeCodeCamp. A missing `browser-use` can be installed with one click
   when `uv` is present.
3. **Browser**: every Chromium browser on the machine is listed (Helium first and
   recommended, then Chrome, Chromium, Edge, Brave, Vivaldi, Opera). Pick one, or paste a path.
4. **Open and start**: the browser opens with remote debugging and a dedicated profile,
   goes to freeCodeCamp, and the engine starts. Each launch step gets a tick.
5. **Live progress**: one clean screen. The header always shows the live step count
   (`33 / 68 steps`), the course blocks get a tick when they finish, and finished steps
   scroll by in a feed. Events, self-repair checkpoints, the AI agent and the process
   output live in a **Details** drawer that is closed by default.

When an MCP client connects, the header flips to **Agent connected**.

```
 Dependencies ── Browser ── Progress               ◔ 33 / 68 steps   ● Agent
┌──────────────────────────────────────────────────────────────────────┐
│  ◔ 48%    33 / 68 steps  ━━━━━━━━●────────          RUNNING   [ Stop ] │
│  ✓ Open Helium  ✓ Debug port 9222  ✓ freeCodeCamp open  ✓ Engine      │
├───────────────────────────────┬──────────────────────────────────────┤
│ ✓ Build a Cat Photo App 12/12 │ NOW   ◌ build-a-tribute-page-step-2   │
│ ✓ CSS Flexbox Quiz     20/20  │ COMPLETED STEPS                       │
│ ◌ Build a Tribute Page  1/6   │ ✓ build-a-tribute-page-step-1         │
└───────────────────────────────┴──────────────────────────────────────┘
```

## Prebuilt package

A standalone Windows build ships in `dist/fcc-filler-app-<version>/` (and as a zip next to it).
That folder contains `fcc-filler-app.exe` and the engine it drives:

```
fcc-filler-app.exe          double-click to open the console
src/fcc_filler/             the Python engine the app runs
```

Because `src/fcc_filler` sits beside the exe, no `--src` is needed there. The machine still
needs Python 3.11+ and `browser-use==1.0.12`, plus a Chromium browser.
`powershell -ExecutionPolicy Bypass -File package.ps1` rebuilds the exe and the zip.

## Requirements

- Windows, macOS or Linux with a desktop session
- Rust 1.80 or newer
- The `fcc-filler` Python package in this repository (`src/fcc_filler`)
- `browser-use` 1.0.12: `uv tool install browser-use==1.0.12`
- A Chromium-based browser: Chrome, Edge, Helium, Brave or Chromium

The app remembers the browser you pick. It launches it with a dedicated profile at
`%LOCALAPPDATA%\fcc-filler-app\browser-profile` (or `~/.local/share/...`), so your
normal browser session is untouched. **Sign in to freeCodeCamp in that window on
the first run** — the app reuses the profile afterwards.

## Build and run

```bash
cd fcc-filler-app
cargo build --release
./target/release/fcc-filler-app
```

On a machine where the MSVC linker is not installed, so build with the GNU toolchain
that is already present:

```bash
cargo +stable-x86_64-pc-windows-gnu build --release
```

Run it from the project root (or pass `--src`) so the engine can be found:

```bash
cargo run --release -- --superblock front-end-development-libraries-v9
```

## What the buttons do

| Control | Effect |
| --- | --- |
| `Open <browser> and start` | Opens the chosen browser with remote debugging on freeCodeCamp, then runs `python -m fcc_filler run --ai mcp` |
| `Stop` | Kills the engine process tree; the browser stays open |
| `Only open browser` | Opens the browser and course tab without starting a run |
| `Mode` | `all`, `quizzes`, `workshops`, `labs` |
| `resume where it stopped` | Skip the steps that already passed |
| `Course` | The superblock slug |
| `Light` / `Dark` | Switches the theme and remembers it |
| `Details` | Opens the events, self-repair, AI agent and process output drawer |

The engine writes live status to `~/fcc-filler-status.json`. The app polls that file
twice a second, so the dashboard, the per-block bars, the checkpoints and the event
log all come from the real run. The engine's stdout and stderr appear under
the **Process output** tab of the Details drawer.

## MCP

The app is an MCP server. It listens on `http://127.0.0.1:8766/mcp` while it runs.

Claude Code:

```bash
claude mcp add --transport http fcc-filler http://127.0.0.1:8766/mcp
```

Any client that takes a JSON config:

```json
{
  "mcpServers": {
    "fcc-filler": {
      "type": "http",
      "url": "http://127.0.0.1:8766/mcp"
    }
  }
}
```

Clients that only speak stdio can use the bridge, which forwards newline-delimited
JSON-RPC to the running app:

```json
{
  "mcpServers": {
    "fcc-filler": {
      "command": "fcc-filler-app",
      "args": ["--mcp-stdio"]
    }
  }
}
```

The header shows **AGENT CONNECTED** with the client name and request counts as soon
as a client calls `initialize`. The badge returns to **AGENT OFFLINE** after 30
minutes without a request, or when the client sends `DELETE /mcp`.

### Tools

| Tool | What it does |
| --- | --- |
| `fcc_status` | Live progress: passed steps, current step, per-kind and per-block counts, checkpoints, agent state |
| `fcc_start` | Open the browser and start the engine. Optional `mode`, `resume`, `superblock` |
| `fcc_stop` | Stop the engine (browser stays open) |
| `fcc_open_browser` | Open the course tab only |
| `fcc_list_tasks` | Labs and last workshop steps waiting for AI-written code |
| `fcc_get_task` | One task: instructions, tests, starter files, workshop step log |
| `fcc_submit_solution` | Send full file contents back to the waiting automation |
| `fcc_app_status` | App state: agent, process, browser port, paths |

`fcc_get_task` and `fcc_submit_solution` use the same task files as the Python
harness: `~/.fcc-filler-ai/inbox/<id>.json` and `~/.fcc-filler-ai/outbox/<id>.json`.

## Command line

```
fcc-filler-app [OPTIONS]        open the desktop app
fcc-filler-app --mcp-stdio      stdio bridge to the running app
fcc-filler-app --headless       no window; MCP and automation only

-s, --superblock <SLUG>   course to fill
    --mode <MODE>         all | quizzes | workshops | labs
    --resume              skip steps that already passed
    --cdp <PORT>          remote-debug port (default 9222)
    --port <PORT>         MCP HTTP port (default 8766)
    --browser <PATH>      Chromium browser to launch
    --python <PATH>       Python used for the engine
    --src <PATH>          the fcc-filler 'src' directory
    --status <PATH>       read the live status from another path
    --auto-start          start the run as soon as the app opens
    --no-browser          do not open a new tab automatically
    --no-splash           skip the splash screen
    --headless            run without the desktop window
```

## Troubleshooting

- **"browser port 9222 closed"** — another browser already holds the profile, or the
  browser refused remote debugging. Close the app's browser window and press
  `Retry` (or `Only open browser`) again. Chrome 136+ requires the dedicated `--user-data-dir` that the
  app passes.
- **"browser-use is not installed"** — press `Install browser-use` on the dependency
  screen (needs `uv`), or run `uv tool install browser-use==1.0.12` and press `Check again`.
- **"fcc-filler sources not found"** — run the app from the project folder, or pass
  `--src C:\path\to\fcc-filler-0.4.0\src`.
- **The run stops on a lab** — that is expected. The engine writes a task; connect an
  MCP agent and it will answer with `fcc_submit_solution`, or write a plan file and use
  the Python CLI.
- **MCP SERVER OFFLINE** — port 8766 is taken. Start with `--port 8767` and point the
  client at the new URL.
