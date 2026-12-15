# fcc-filler-app (CodeCamp)

Desktop app for the `fcc-filler` Python automation engine, packaged as a Windows
executable with its source code included.

## Quick start (Windows)

Double-click `fcc-filler-app.exe` in this folder.

The executable finds the Python engine in the bundled `src/` folder, so no
`--src` argument is required. Requirements on the machine:

- Python 3.11+
- `browser-use==1.0.12` (`uv tool install browser-use==1.0.12`)
- A Chromium-based browser (Helium, Chrome, Edge, Brave, etc.)

## Folder layout

```
fcc-filler-app.exe          ready-to-run Windows build
src/fcc_filler/             Python engine sources used by the executable
source/                     Rust desktop app sources (Cargo project)
  Cargo.toml
  Cargo.lock
  package.ps1               builds and packages the app
  src/                      Rust source files
  README.md                 upstream app documentation
```

## Build from source

```powershell
cd source
cargo +stable-x86_64-pc-windows-gnu build --release
```

The built executable is `source\target\release\fcc-filler-app.exe`. The bundled
`source\src\embedded_engine.rs` includes the Python engine from `src\fcc_filler`
relative to this repository root.
