<div align="center">
  <img src="assets/freecodex-logo.png" alt="freeCodeX logo" width="620">

  <h1>freeCodeX</h1>
  <p><strong>AI-assisted freeCodeCamp automation</strong></p>

  <p>
    <img src="https://img.shields.io/badge/status-early%20beta-orange" alt="Early beta">
    <img src="https://img.shields.io/badge/version-v0.6.0-blue" alt="Version 0.6.0">
    <img src="https://img.shields.io/badge/desktop-Rust-informational" alt="Rust">
    <img src="https://img.shields.io/badge/backend-Python-yellow" alt="Python">
  </p>
</div>

---

> **⚠️ Early beta:** freeCodeX is still in development and is not a finished product. Features may be incomplete or unstable, and some challenge types may not be supported.

## Overview

freeCodeX is a desktop application that automates selected freeCodeCamp challenges in a Chromium-based browser. It supports quiz and coding workflows, progress tracking, and optional AI assistance through an API or an MCP-compatible agent.

## Features

- Desktop interface built with **Rust** and `egui`.
- **Python** backend for course handling and browser automation.
- Chromium-based browser support.
- Quiz, workshop, and lab modes.
- Progress tracking and resume support.
- Optional AI coding assistance through Anthropic API or MCP.
- Local MCP interface for compatible AI agents.

## Release — v0.6.0

The release package includes the Windows executable and the source code.

### Requirements

- Windows
- Python 3.11+
- Chromium-based browser
- `browser-use==1.0.12`
- `uv`

### Quick start

1. Download and extract the **v0.6.0** release package.
2. Install Python 3.11 or newer.
3. Install the required browser automation package:

   ```powershell
   uv tool install browser-use==1.0.12
   ```

4. Run `fcc-filler-app.exe`.
5. Complete the setup checks, choose your browser and course, then start.

## How it works

The Rust desktop app handles the interface, setup checks, browser launch, and process control. It starts the Python backend, which handles course steps, browser automation, progress, and challenge processing.

For supported coding tasks, the backend can use the Anthropic API or exchange tasks and solutions with an external AI agent through MCP.

```text
Rust desktop app
      │
      ├── Starts and monitors
      ▼
Python automation backend
      │
      ├── Controls
      ▼
Chromium browser
      │
      └── freeCodeCamp

Optional: MCP ↔ external AI agent
```

## Project structure

```text
freeCodeX/
├── fcc-filler-app.exe
├── src/                 # Python backend
└── source/              # Rust desktop application
```

## MCP

The desktop application provides a local MCP endpoint:

```text
http://127.0.0.1:8766/mcp
```

Available tools include status checks, starting and stopping automation, opening the browser, retrieving coding tasks, and submitting solutions.

## Legal notices and disclaimers

- freeCodeX is an independent project. It is **not affiliated with, sponsored by, or endorsed by freeCodeCamp**.
- freeCodeCamp and its name, logo, website, and learning materials belong to their respective owners.
- This project interacts with a third-party website. Use is subject to that website's applicable terms and policies.
- The software is provided **“AS IS”**, without warranties of any kind, to the extent permitted by law.
- AI-generated answers and code may be incorrect or incomplete. Review generated output before using it.
- Third-party tools and services are governed by their own licenses and terms.

---

<div align="center">
  **freeCodeX · v0.6.0 · Early Beta**
</div>
