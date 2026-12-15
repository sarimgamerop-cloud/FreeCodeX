//! Dependency checks that run before a launch, and the one-click fixes.

use std::net::{TcpStream, ToSocketAddrs};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::config::{self, Options};
use crate::state::{Check, Shared, StepState};

pub const BROWSER_USE_PIN: &str = "1.0.12";

fn blank(id: &'static str, label: &str) -> Check {
    Check {
        id,
        label: label.to_string(),
        detail: "waiting".to_string(),
        hint: String::new(),
        state: StepState::Pending,
        fixable: false,
    }
}

/// The list shown on the setup screen, in the order it is checked.
pub fn blank_checks() -> Vec<Check> {
    vec![
        blank("python", "Python 3.11 or newer"),
        blank("browser-use", "browser-use"),
        blank("engine", "fcc-filler engine"),
        blank("browser", "Chromium browser"),
        blank("mcp", "MCP endpoint"),
        blank("network", "freeCodeCamp reachable"),
    ]
}

/// Run every check on a worker thread; results appear one by one.
pub fn spawn_checks(shared: Shared) {
    {
        let mut state = shared.lock().unwrap();
        if state.checks_running {
            return;
        }
        state.checks_running = true;
        state.checks = blank_checks();
        state.wake();
    }
    thread::spawn(move || {
        let ids: Vec<&'static str> = blank_checks().iter().map(|c| c.id).collect();
        for id in ids {
            update(&shared, id, StepState::Active, "checking...", "", false);
            thread::sleep(Duration::from_millis(260)); // lets the eye follow the list
            let options = shared.lock().unwrap().options.clone();
            let result = run_one(&shared, &options, id);
            update(
                &shared,
                id,
                result.state,
                &result.detail,
                &result.hint,
                result.fixable,
            );
        }
        let mut state = shared.lock().unwrap();
        state.checks_running = false;
        state.wake();
    });
}

fn update(shared: &Shared, id: &str, st: StepState, detail: &str, hint: &str, fixable: bool) {
    let mut state = shared.lock().unwrap();
    if let Some(check) = state.checks.iter_mut().find(|c| c.id == id) {
        check.state = st;
        check.detail = detail.to_string();
        check.hint = hint.to_string();
        check.fixable = fixable;
    }
    state.wake();
}

struct Outcome {
    state: StepState,
    detail: String,
    hint: String,
    fixable: bool,
}

impl Outcome {
    fn ok(detail: impl Into<String>) -> Self {
        Self {
            state: StepState::Done,
            detail: detail.into(),
            hint: String::new(),
            fixable: false,
        }
    }
    fn warn(detail: impl Into<String>, hint: impl Into<String>) -> Self {
        Self {
            state: StepState::Warn,
            detail: detail.into(),
            hint: hint.into(),
            fixable: false,
        }
    }
    fn fail(detail: impl Into<String>, hint: impl Into<String>) -> Self {
        Self {
            state: StepState::Failed,
            detail: detail.into(),
            hint: hint.into(),
            fixable: false,
        }
    }
}

fn run_one(shared: &Shared, options: &Options, id: &str) -> Outcome {
    match id {
        "python" => check_python(options),
        "browser-use" => check_browser_use(),
        "engine" => check_engine(options),
        "browser" => check_browser(shared, options),
        "mcp" => check_mcp(shared, options),
        "network" => check_network(),
        _ => Outcome::ok("ok"),
    }
}

// ---------------------------------------------------------------- checks

/// "Python 3.12.3" -> (3, 12)
pub fn parse_python_version(text: &str) -> Option<(u32, u32)> {
    let rest = text.trim().strip_prefix("Python")?.trim();
    let mut parts = rest.split('.');
    let major = parts.next()?.trim().parse().ok()?;
    let minor = parts
        .next()?
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()
        .ok()?;
    Some((major, minor))
}

fn check_python(options: &Options) -> Outcome {
    let mut command = Command::new(&options.python);
    command
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    config::quiet(&mut command);
    match command.output() {
        Ok(output) => {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            match parse_python_version(&text) {
                Some((major, minor)) if (major, minor) >= (3, 11) => {
                    Outcome::ok(text.trim().to_string())
                }
                Some((major, minor)) => Outcome::fail(
                    format!("found Python {major}.{minor}"),
                    "install Python 3.11 or newer from python.org",
                ),
                None => Outcome::fail(
                    format!("{} did not report a version", options.python),
                    "install Python 3.11 or newer, or pass --python <path>",
                ),
            }
        }
        Err(_) => Outcome::fail(
            "python was not found",
            "install Python 3.11 or newer, or pass --python <path>",
        ),
    }
}

fn find_uv() -> Option<std::path::PathBuf> {
    config::which("uv")
}

fn installed_browser_use_version() -> Option<String> {
    let uv = find_uv()?;
    let mut command = Command::new(uv);
    command
        .args(["tool", "list"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    config::quiet(&mut command);
    let output = command.output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    text.lines()
        .find(|line| line.trim_start().starts_with("browser-use"))
        .and_then(|line| line.split_whitespace().nth(1))
        .map(|version| version.trim_start_matches('v').to_string())
}

fn check_browser_use() -> Outcome {
    match config::find_browser_use() {
        Some(path) => match installed_browser_use_version() {
            Some(version) if version != BROWSER_USE_PIN => Outcome::warn(
                format!("version {version} (the engine expects {BROWSER_USE_PIN})"),
                format!("uv tool install browser-use=={BROWSER_USE_PIN} --force"),
            ),
            Some(version) => Outcome::ok(format!("version {version}")),
            None => Outcome::ok(path.display().to_string()),
        },
        None => {
            let mut outcome = Outcome::fail(
                "not installed",
                format!("uv tool install browser-use=={BROWSER_USE_PIN}"),
            );
            outcome.fixable = find_uv().is_some();
            if !outcome.fixable {
                outcome.hint = format!(
                    "install uv (docs.astral.sh/uv), then: uv tool install browser-use=={BROWSER_USE_PIN}"
                );
            }
            outcome
        }
    }
}

fn check_engine(options: &Options) -> Outcome {
    let src = config::repo_src(options);
    if src.join("fcc_filler").join("__init__.py").is_file() {
        Outcome::ok(src.display().to_string())
    } else {
        Outcome::fail(
            format!("not found at {}", src.display()),
            "run the app from the project folder or pass --src <path>",
        )
    }
}

fn check_browser(shared: &Shared, options: &Options) -> Outcome {
    let found = config::detect_browsers(options);
    let outcome = if found.is_empty() {
        Outcome::fail(
            "no Chromium browser found",
            "install Helium, Chrome, Edge or Brave",
        )
    } else if found[0].helium {
        let others = found.len() - 1;
        if others == 0 {
            Outcome::ok("Helium")
        } else {
            Outcome::ok(format!("Helium and {others} more"))
        }
    } else {
        let names: Vec<&str> = found.iter().take(3).map(|b| b.name.as_str()).collect();
        Outcome::ok(format!(
            "{} (Helium not found, you can pick one next)",
            names.join(", ")
        ))
    };
    shared.lock().unwrap().browsers = found;
    outcome
}

fn check_mcp(shared: &Shared, options: &Options) -> Outcome {
    match &shared.lock().unwrap().mcp_error {
        None => Outcome::ok(format!("listening on 127.0.0.1:{}", options.mcp_port)),
        Some(error) => Outcome::warn(
            error.clone(),
            "start with --port <other> if an AI agent should connect",
        ),
    }
}

fn check_network() -> Outcome {
    let reachable = "www.freecodecamp.org:443"
        .to_socket_addrs()
        .ok()
        .and_then(|mut addrs| {
            addrs.find_map(|addr| TcpStream::connect_timeout(&addr, Duration::from_secs(4)).ok())
        })
        .is_some();
    if reachable {
        Outcome::ok("www.freecodecamp.org")
    } else {
        Outcome::warn(
            "could not reach freecodecamp.org",
            "check your internet connection",
        )
    }
}

// ---------------------------------------------------------------- fixes

/// `uv tool install browser-use==<pin>`, then run the checks again.
pub fn install_browser_use(shared: Shared) {
    thread::spawn(move || {
        let Some(uv) = find_uv() else {
            shared
                .lock()
                .unwrap()
                .set_toast("uv is not installed: docs.astral.sh/uv");
            return;
        };
        update(
            &shared,
            "browser-use",
            StepState::Active,
            "installing with uv...",
            "",
            false,
        );
        let mut command = Command::new(uv);
        command
            .args(["tool", "install", &format!("browser-use=={BROWSER_USE_PIN}")])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        config::quiet(&mut command);
        let ok = match command.output() {
            Ok(output) => {
                let mut state = shared.lock().unwrap();
                for line in String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .chain(String::from_utf8_lossy(&output.stderr).lines())
                {
                    state.push_log(format!("uv: {line}"));
                }
                output.status.success()
            }
            Err(error) => {
                shared
                    .lock()
                    .unwrap()
                    .push_log(format!("ERR cannot run uv: {error}"));
                false
            }
        };
        {
            let mut state = shared.lock().unwrap();
            state.set_toast(if ok {
                "browser-use installed"
            } else {
                "browser-use install failed, see the details panel"
            });
            state.checks_running = false;
        }
        spawn_checks(shared);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_python_versions() {
        assert_eq!(parse_python_version("Python 3.12.3\n"), Some((3, 12)));
        assert_eq!(parse_python_version("Python 3.11.0rc1"), Some((3, 11)));
        assert_eq!(parse_python_version("Python 2.7.18"), Some((2, 7)));
        assert_eq!(parse_python_version("not python"), None);
    }

    #[test]
    fn version_gate() {
        assert!((3, 12) >= (3, 11));
        assert!((3, 10) < (3, 11));
        assert!((4, 0) >= (3, 11));
    }

    #[test]
    fn six_checks() {
        assert_eq!(blank_checks().len(), 6);
    }
}
