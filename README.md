<div align="center">

<img src="assets/freecodex-logo.png" alt="freeCodeX logo" width="720">

</div>

# freeCodeX

### A desktop interface for freeCodeCamp browser automation

<p align="center">
<img src="https://img.shields.io/badge/status-early%20beta-orange" alt="Early beta">
<img src="https://img.shields.io/badge/release-v0.6.0-blue" alt="Release v0.6.0">
<img src="https://img.shields.io/badge/desktop-Rust-informational" alt="Rust desktop app">
<img src="https://img.shields.io/badge/engine-Python-yellow" alt="Python backend">
</p>
<p align="center">
<strong>A Rust desktop application with a Python automation engine and
MCP integration.</strong>
</p>
<p align="center">
<a href="#overview">Overview</a> · <a href="#features">Features</a> ·
<a href="#getting-started">Getting Started</a> ·
<a href="#how-it-works">Architecture</a> ·
<a href="#legal-notices-and-disclaimers">Legal</a>
</p>

------------------------------------------------------------------------

> [!WARNING] **freeCodeX is an early beta, not a finished or
> production-ready product.** Expect bugs, incomplete behaviour,
> changing interfaces, unsupported challenge types, and occasional
> failed or interrupted runs. Back up important data and review what the
> application does before using it.

## ⚠️ Early Beta — Important

This release is shared for testing and experimentation.

- Features may be incomplete, unstable, or change without notice.
- Automation can select an incorrect answer, fail to submit a challenge,
  or stop unexpectedly.
- AI-generated code can be incorrect, insecure, or fail the challenge
  tests.
- Browser updates and changes to freeCodeCamp’s website may break
  automation.
- Not every freeCodeCamp challenge type is supported. Fill-in-the-blank
  challenges are explicitly marked unsupported by the current engine.
- Progress tracking and resume behaviour should be treated as helpful
  conveniences, not a guarantee that every completed step has been
  recorded correctly.
- The application does not guarantee course completion, certification,
  learning outcomes, or uninterrupted operation.

**Please report reproducible bugs with the app version, operating
system, selected browser, relevant logs, and steps to reproduce. Do not
include passwords, session cookies, API keys, or other secrets in bug
reports.**

## 📌 Overview

**freeCodeX** is the project branding for `fcc-filler-app`, a desktop
application that provides a graphical interface for the `fcc-filler`
Python automation engine.

The application is designed to automate selected freeCodeCamp learning
challenges in a Chromium-based browser. Depending on the challenge type
and available data, the engine can process quizzes, workshop steps, and
labs. It also provides progress reporting, optional resume support,
checkpoint checks, and an MCP interface that lets a compatible external
AI agent help with tasks requiring generated code.

The project is made of two main parts:

- **Rust desktop application** — the native window, setup checks,
  browser selection and launch, process management, live status display,
  and MCP endpoint.
- **Python backend** — course/challenge handling, browser automation
  orchestration, progress tracking, checkpoint logic, and optional
  AI-assisted code tasks.

freeCodeX is not an official freeCodeCamp product and is not affiliated
with or endorsed by freeCodeCamp.

## ✨ Features

- **Desktop application:** Native Rust interface built with `egui` /
  `eframe`.
- **Guided setup:** Checks for Python, `browser-use`, engine files, a
  Chromium-based browser, the MCP endpoint, and a freeCodeCamp
  connection.
- **Browser selection:** Detects supported Chromium-based browsers and
  lets you choose one or provide a browser path.
- **Dedicated browser profile:** Launches the selected browser with a
  separate profile so the automation does not intentionally reuse your
  normal browser profile.
- **Challenge modes:** `all`, `quizzes`, `workshops`, and `labs`.
- **Progress view:** Displays the current step, completed steps, block
  progress, events, and process output.
- **Resume option:** Can skip steps recorded as passed in a previous
  run.
- **Checkpoints and repair attempts:** Can check the course dashboard
  after a block and retry some steps that remain open.
- **AI-assisted coding tasks:** Supports a direct Anthropic API backend
  or an external MCP-connected agent for supported labs and final
  workshop steps.
- **MCP integration:** Exposes tools for starting automation, checking
  status, retrieving tasks, and submitting code.
- **Light and dark themes:** The desktop interface includes theme
  selection.

> [!NOTE] The feature list describes the implementation included in
> this early beta. It does not mean every feature will work reliably on
> every machine, browser version, course, or challenge.

## 📦 Release Package

The **v0.6.0** release package includes the Windows application
executable and the project source code.

The supplied project layout includes:

``` text
freeCodeX/
├── fcc-filler-app.exe       # Windows desktop application
├── README.md
├── src/
│   └── fcc_filler/          # Python backend used by the app
└── source/
    ├── Cargo.toml           # Rust package manifest
    ├── Cargo.lock
    ├── package.ps1          # Windows packaging script
    ├── README.md
    └── src/                 # Rust desktop application source
```

The Rust application also embeds the Python engine sources and extracts
them into its application-data directory when needed. The release
package includes the Python source folder as well, which is useful for
inspection and development.

## 🚀 Getting Started

### Windows — using the v0.6.0 release

1.  Download the **v0.6.0** release package from the project’s Releases
    page.

2.  Extract the archive to a normal folder. Do not run the executable
    from inside the compressed archive.

3.  Make sure Python **3.11 or newer** is installed.

4.  Install the required `browser-use` version:

    ``` powershell
    uv tool install browser-use==1.0.12
    ```

    If `uv` is not installed, install it using the official instructions
    at <https://docs.astral.sh/uv/>.

5.  Install or choose a supported Chromium-based browser, such as
    Chrome, Edge, Brave, Chromium, or Helium.

6.  Run `fcc-filler-app.exe`.

7.  Follow the dependency checks in the application. If a required
    dependency is missing, resolve it and use the app’s recheck option.

8.  Select the browser you want to use.

9.  Choose the course/superblock and mode, then start the run.

10. On the first launch, sign in to freeCodeCamp in the browser window
    opened by the application. The app uses its dedicated browser
    profile on later runs.

**Do not share the dedicated browser profile.** It may contain an
authenticated website session.

### Requirements

| Requirement        | Details                                                                                                |
|--------------------|--------------------------------------------------------------------------------------------------------|
| Operating system   | Windows release package; source project targets desktop platforms supported by its dependencies        |
| Python             | 3.11 or newer                                                                                          |
| Browser automation | `browser-use==1.0.12`                                                                                  |
| Browser            | Chromium-based browser                                                                                 |
| Internet           | Required to access freeCodeCamp and, if selected, the AI provider                                      |
| AI                 | Optional; direct API mode needs an Anthropic API key, while MCP mode needs a compatible external agent |

> [!IMPORTANT] The Windows release is the simplest way to try the
> application. Building from source requires a working Rust toolchain
> and the Python/browser dependencies. The release executable does not
> remove the Python and `browser-use` runtime requirements described
> above.

## 🧭 Using the Application

The desktop interface guides you through setup and operation:

1.  **Dependency checks** — confirms whether required runtime components
    can be found.
2.  **Browser selection** — choose a detected browser or enter its
    executable path.
3.  **Course and mode** — select the course/superblock and the type of
    challenges to process.
4.  **Start** — the app launches the browser with remote debugging and
    starts the Python engine.
5.  **Monitor** — watch the live step count, current challenge, block
    progress, and status.
6.  **Details** — inspect events, checkpoint/repair information, AI
    activity, and process output.
7.  **Stop** — stops the automation process. The browser may remain
    open.

### Modes

| Mode        | Intended scope                                                          |
|-------------|-------------------------------------------------------------------------|
| `all`       | Quizzes, code/workshop challenges, labs, and other supported steps      |
| `quizzes`   | Quiz and other non-code steps; does not process code challenges or labs |
| `workshops` | Quiz, code/workshop, and other non-lab steps                            |
| `labs`      | Lab challenges only                                                     |

Actual handling depends on challenge data and the current engine
implementation. Unsupported challenge types may be skipped or reported.

### Resume and progress

When resume is enabled, the engine consults its locally stored record of
steps that previously passed and skips those steps. This is not a
server-side backup and should not be treated as proof that the website’s
course state and local progress record are always identical.

The engine writes status information to:

``` text
~/fcc-filler-status.json
```

The application polls this status file to update the interface. The
engine also writes a progress log and stores completion records in its
local cache.

## 🧠 AI and MCP Integration

AI assistance is optional. The automation does not require an AI model
for every supported challenge.

### Direct Anthropic API mode

The Python backend can call Anthropic’s Messages API for supported
code-generation tasks.

- Set `ANTHROPIC_API_KEY` in the environment before starting the
  application in API mode.
- `FCC_MODEL` can be used to select the model identifier expected by the
  backend.
- API usage may incur charges under your Anthropic account.
- Exercise instructions, starter files, tests, and related task context
  may be sent to the configured AI provider.

Never place API keys in source code, screenshots, logs, issue reports,
or public repositories.

### MCP agent mode

In MCP mode, the backend creates a task for an external compatible AI
agent. The agent retrieves the task, prepares code, and submits the
resulting file contents. The automation then picks up the response.

The desktop application exposes its MCP endpoint at:

``` text
http://127.0.0.1:8766/mcp
```

The endpoint is intended for local use. Do not expose it to the public
internet or an untrusted network.

Example MCP client configuration for clients that support HTTP MCP
endpoints:

``` json
{
  "mcpServers": {
    "freecodex": {
      "type": "http",
      "url": "http://127.0.0.1:8766/mcp"
    }
  }
}
```

Some clients use a different configuration format or transport. Follow
the documentation for your MCP client.

### Available MCP tools

| Tool                  | Purpose                                              |
|-----------------------|------------------------------------------------------|
| `fcc_status`          | Read current run status and progress                 |
| `fcc_start`           | Start the automation                                 |
| `fcc_stop`            | Stop the automation                                  |
| `fcc_open_browser`    | Open the course in the selected browser              |
| `fcc_list_tasks`      | List tasks waiting for generated code                |
| `fcc_get_task`        | Retrieve task instructions, tests, and starter files |
| `fcc_submit_solution` | Submit generated file contents for a task            |
| `fcc_app_status`      | Read application, browser, process, and agent status |

The desktop app’s HTTP MCP interface and the Python harness’s stdio MCP
server are related but separate entry points. The desktop app starts its
own local HTTP endpoint; the Python package also contains a stdio MCP
server for compatible clients.

## 🏗️ How It Works

At a high level, the application coordinates the browser and Python
engine:

``` text
┌────────────────────────────────────┐
│          Rust desktop app          │
│  UI · setup · browser · processes  │
└─────────────────┬──────────────────┘
                  │ starts / monitors
                  ▼
┌────────────────────────────────────┐
│           Python backend           │
│ course data · runner · automation │
│ progress · checkpoints · AI tasks │
└─────────────────┬──────────────────┘
                  │ browser-use / CDP
                  ▼
┌────────────────────────────────────┐
│       Chromium-based browser       │
│         freeCodeCamp course        │
└────────────────────────────────────┘
                  ▲
                  │ optional task exchange
┌─────────────────┴──────────────────┐
│       External MCP AI agent        │
│   retrieves task → returns files   │
└────────────────────────────────────┘
```

### Backend flow, briefly

1.  The Rust application checks dependencies and launches the selected
    Chromium browser with a dedicated profile and remote-debugging port.
2.  It starts the Python automation engine and supplies the selected
    course, mode, and runtime options.
3.  The Python course module builds the list of challenge steps and
    retrieves challenge data.
4.  The runner classifies supported steps and uses the browser
    automation harness to interact with the challenge page.
5.  For code tasks that need AI assistance, the backend can call the
    configured Anthropic API or create an MCP task for an external
    agent.
6.  The runner submits or checks the result, records progress, and may
    perform dashboard checkpoints and limited repair attempts.
7.  The Python backend writes live status to a JSON file. The Rust
    application reads that status and updates the desktop interface.
8.  The MCP endpoint allows a compatible agent to query status and,
    where supported, help with pending code tasks.

### Repository structure

``` text
freeCodeX/
├── fcc-filler-app.exe
├── README.md
├── src/
│   └── fcc_filler/
│       ├── __init__.py
│       ├── __main__.py
│       ├── ai.py              # Optional AI backends and task exchange
│       ├── cli.py             # Python command-line entry points
│       ├── course.py          # Course/challenge data and step helpers
│       ├── dashboard.py       # Dashboard checks and reporting
│       ├── harness.py         # Browser-use interaction helpers
│       ├── mcp_server.py      # Python stdio MCP server
│       ├── runner.py          # Main challenge-processing loop
│       ├── status.py          # Progress/status file handling
│       ├── web.py             # Local dashboard server
│       └── web/
│           └── dashboard.html # Dashboard interface
└── source/
    ├── Cargo.toml
    ├── Cargo.lock
    ├── package.ps1
    ├── README.md
    └── src/
        ├── main.rs            # Rust application entry point
        ├── automation.rs      # Browser and engine process control
        ├── config.rs          # Arguments, paths, and configuration
        ├── embedded_engine.rs # Bundles/extracts Python engine sources
        ├── mcp.rs              # Desktop app MCP endpoint and bridge
        ├── setup.rs            # Dependency and environment checks
        ├── state.rs            # Shared app state and status polling
        ├── theme.rs            # UI theme definitions
        └── ui.rs               # Desktop interface
```

## 🛠️ Building from Source

### Rust desktop application

Install Rust using <https://www.rust-lang.org/tools/install>, then from
the repository root:

``` powershell
cd source
cargo +stable-x86_64-pc-windows-gnu build --release
```

The packaging script expects the `stable-x86_64-pc-windows-gnu`
toolchain to be installed. It builds the Windows executable and stages a
versioned release directory and ZIP package.

To install that toolchain if needed:

``` powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
```

The Python engine source is embedded into the Rust executable at build
time by `embedded_engine.rs`. The runtime still requires Python and
`browser-use` as described above.

## 🔧 Troubleshooting

| Problem                                             | Things to check                                                                                                                       |
|-----------------------------------------------------|---------------------------------------------------------------------------------------------------------------------------------------|
| Browser debugging port `9222` is unavailable        | Close an existing app-launched browser session and retry. Another process may already be using the port.                              |
| `browser-use` is missing                            | Install the pinned version with `uv tool install browser-use==1.0.12`, then run the dependency check again.                           |
| Python is not detected                              | Confirm Python 3.11+ is installed and available to the application.                                                                   |
| The browser opens but freeCodeCamp is not signed in | Sign in manually in the dedicated browser profile.                                                                                    |
| A challenge does not complete                       | Check the Details panel and process output. The challenge may be unsupported or the website may have changed.                         |
| An AI task remains pending                          | Confirm the selected AI mode, API key or MCP client connection, and whether the agent has retrieved and submitted the task.           |
| MCP endpoint cannot start                           | Check whether port `8766` is already in use. Do not expose the endpoint publicly.                                                     |
| Progress appears inconsistent                       | Compare the local status/log files with the course state in freeCodeCamp. Local resume records are not authoritative website records. |

## 🔐 Security and Privacy Notes

- Use the application only on a machine and account you are authorized
  to use.
- The app launches a dedicated browser profile, but that profile can
  still contain an authenticated freeCodeCamp session.
- Protect the browser profile and local application data as you would
  protect other signed-in browser data.
- Keep the MCP endpoint bound to localhost. Do not port-forward it or
  expose it to public networks.
- Keep API keys in environment variables or a trusted secrets manager.
  Never commit them.
- If you use direct AI mode, review the AI provider’s current privacy
  and data-handling terms before sending challenge content.
- Inspect generated code before relying on it or running it outside the
  challenge environment.
- Download release packages only from the project’s official release
  location, and verify published checksums when available.

## ⚖️ Legal Notices and Disclaimers

### Independent project; no affiliation

freeCodeX / `fcc-filler-app` is an independent, community-developed
project. It is **not affiliated with, sponsored by, approved by, or
endorsed by freeCodeCamp**.

“freeCodeCamp” is referenced only to identify the third-party learning
platform with which this software is designed to interact. The
freeCodeCamp name, logo, trademarks, website, curriculum, and other
related materials belong to their respective owners. This project does
not claim ownership of them.

The freeCodeX name and logo are project branding and should not be
interpreted as official freeCodeCamp branding.

### Use of automation

This software interacts with a third-party website through browser
automation. Website features, policies, terms, and technical behaviour
may change. Before using the software, review the current terms,
policies, and guidance published by freeCodeCamp and make sure your use
is permitted.

You are responsible for your use of this software, your account
activity, and compliance with applicable third-party terms and laws. The
maintainers do not guarantee that automated activity is accepted or
supported by the third-party platform.

### No warranty

This software is provided **“AS IS” and “AS AVAILABLE,” without
warranties of any kind**, to the maximum extent permitted by applicable
law. The maintainers make no guarantees regarding accuracy, reliability,
availability, fitness for a particular purpose, non-infringement, or
successful completion of any course or challenge.

### Limitation of responsibility

To the maximum extent permitted by applicable law, the project
contributors are not responsible for losses, account restrictions, data
loss, failed submissions, incorrect answers, generated-code defects,
service interruptions, or other consequences arising from the use of or
inability to use this software. Nothing in this notice excludes
liability that cannot legally be excluded.

### Third-party software and services

This project relies on third-party software and services, including Rust
crates, Python packages, Chromium-based browsers, `browser-use`,
freeCodeCamp, and optionally Anthropic or an MCP-compatible AI client.
Those components are governed by their own licenses, terms, and privacy
policies. Their names and trademarks remain the property of their
respective owners.

The Rust package manifest declares an MIT license for this project.
Check the distributed source package for the applicable license text and
third-party notices before redistributing binaries or modified versions.

### AI-generated output

AI-generated code and answers may be inaccurate, incomplete, insecure,
or unsuitable. You are responsible for reviewing, testing, and deciding
whether to use any generated output. No AI provider is represented as a
sponsor or partner of this project.

------------------------------------------------------------------------

## 🤝 Contributing and Bug Reports

Contributions, issue reports, and practical feedback are welcome.

When reporting a bug, include:

- Release version (for example, `v0.6.0`).
- Operating system and version.
- Browser name and version.
- The selected course and mode.
- A concise description of what happened and what you expected.
- Relevant sanitized application logs or error messages.

**Remove secrets and personal information before sharing logs.** Never
attach browser profiles, cookies, passwords, API keys, or private
account data.

## 📄 Project Status

| Item                 | Status                             |
|----------------------|------------------------------------|
| Release              | `v0.6.0`                           |
| Maturity             | Early beta                         |
| Desktop application  | Rust                               |
| Automation backend   | Python                             |
| Browser automation   | `browser-use`                      |
| AI integration       | Optional Anthropic API / MCP agent |
| Production readiness | Not production-ready               |

------------------------------------------------------------------------

<div align="center">

**freeCodeX — an experimental desktop interface for freeCodeCamp
automation.**

Built with Rust, Python, and MCP.

</div>
