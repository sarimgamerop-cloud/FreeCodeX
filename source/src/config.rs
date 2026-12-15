//! Paths, command line, browser discovery and small OS helpers.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

pub const DEFAULT_SUPERBLOCK: &str = "front-end-development-libraries-v9";
pub const DEFAULT_CDP_PORT: u16 = 9222;
pub const DEFAULT_MCP_PORT: u16 = 8766;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct Options {
    pub superblock: String,
    pub mode: String,
    pub resume: bool,
    pub cdp_port: u16,
    pub mcp_port: u16,
    pub browser: Option<PathBuf>,
    pub python: String,
    pub src: Option<PathBuf>,
    pub status_path: PathBuf,
    pub log_path: PathBuf,
    pub ai_dir: PathBuf,
    pub headless: bool,
    pub mcp_stdio: bool,
    pub auto_start: bool,
    pub open_browser: bool,
    pub splash: bool,
}

pub fn parse_args() -> Options {
    let args: Vec<String> = env::args().skip(1).collect();
    let home = home_dir();
    let mut opts = Options {
        superblock: DEFAULT_SUPERBLOCK.to_string(),
        mode: "all".to_string(),
        resume: false,
        cdp_port: DEFAULT_CDP_PORT,
        mcp_port: DEFAULT_MCP_PORT,
        browser: None,
        python: "python".to_string(),
        src: None,
        status_path: home.join("fcc-filler-status.json"),
        log_path: home.join("fcc-filler-progress.log"),
        ai_dir: env::var_os("FCC_AI_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".fcc-filler-ai")),
        headless: false,
        mcp_stdio: false,
        auto_start: false,
        open_browser: true,
        splash: true,
    };

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--help" | "-h" => {
                print_help();
                std::process::exit(0);
            }
            "--version" | "-V" => {
                println!("fcc-filler-app {VERSION}");
                std::process::exit(0);
            }
            "--superblock" | "-s" => opts.superblock = take_value(&args, &mut i, arg),
            "--mode" => {
                let mode = take_value(&args, &mut i, arg);
                if !matches!(mode.as_str(), "all" | "quizzes" | "workshops" | "labs") {
                    eprintln!("mode must be one of: all, quizzes, workshops, labs");
                    std::process::exit(2);
                }
                opts.mode = mode;
            }
            "--resume" => opts.resume = true,
            "--cdp" => opts.cdp_port = take_port(&args, &mut i, arg),
            "--port" | "--mcp-port" => opts.mcp_port = take_port(&args, &mut i, arg),
            "--browser" => opts.browser = Some(PathBuf::from(take_value(&args, &mut i, arg))),
            "--python" => opts.python = take_value(&args, &mut i, arg),
            "--src" => opts.src = Some(PathBuf::from(take_value(&args, &mut i, arg))),
            "--status" => opts.status_path = PathBuf::from(take_value(&args, &mut i, arg)),
            "--headless" => opts.headless = true,
            "--mcp-stdio" => opts.mcp_stdio = true,
            "--auto-start" => opts.auto_start = true,
            "--no-browser" => opts.open_browser = false,
            "--no-splash" => opts.splash = false,
            other => {
                eprintln!("unknown argument: {other}");
                eprintln!("try: fcc-filler-app --help");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    if let Some(src) = env::var_os("FCC_FILLER_SRC") {
        if opts.src.is_none() {
            opts.src = Some(PathBuf::from(src));
        }
    }
    if let Some(browser) = env::var_os("FCC_BROWSER") {
        if opts.browser.is_none() {
            opts.browser = Some(PathBuf::from(browser));
        }
    }
    if let Some(python) = env::var_os("FCC_PYTHON") {
        opts.python = python.to_string_lossy().to_string();
    } else if let Some(found) = which("python")
        .or_else(|| which("python3"))
        .or_else(|| which("py"))
    {
        opts.python = found.to_string_lossy().to_string();
    }
    opts
}

fn take_value(args: &[String], i: &mut usize, flag: &str) -> String {
    *i += 1;
    match args.get(*i) {
        Some(value) if !value.starts_with("--") => value.clone(),
        _ => {
            eprintln!("{flag} needs a value");
            std::process::exit(2);
        }
    }
}

fn take_port(args: &[String], i: &mut usize, flag: &str) -> u16 {
    let value = take_value(args, i, flag);
    match value.parse::<u16>() {
        Ok(port) if port > 0 => port,
        _ => {
            eprintln!("{flag} needs a port number");
            std::process::exit(2);
        }
    }
}

fn print_help() {
    println!(
        "fcc-filler-app {VERSION}
A desktop app for fcc-filler: checks dependencies, opens a remote-debug Chromium
(Helium preferred) on freeCodeCamp, runs the filler, shows live progress and
serves an MCP endpoint.

USAGE:
  fcc-filler-app [OPTIONS]              open the desktop app
  fcc-filler-app --mcp-stdio            stdio bridge to the running app
  fcc-filler-app --headless             no window; MCP + automation only

OPTIONS:
  -s, --superblock <SLUG>   course to fill (default: {DEFAULT_SUPERBLOCK})
      --mode <MODE>         all | quizzes | workshops | labs
      --resume              skip steps that already passed
      --cdp <PORT>          remote-debug port (default: {DEFAULT_CDP_PORT})
      --port <PORT>         MCP HTTP port (default: {DEFAULT_MCP_PORT})
      --browser <PATH>      Chromium browser to launch
      --python <PATH>       Python used to run the fcc-filler engine
      --src <PATH>          fcc-filler 'src' directory (auto-detected)
      --status <PATH>       read the live status from this path instead of ~/fcc-filler-status.json
      --auto-start          start the run as soon as the app opens
      --no-browser          do not open a new browser tab automatically
      --no-splash           skip the splash screen
      --headless            run the MCP server without the desktop window
      --mcp-stdio           bridge stdio MCP to the running app
  -h, --help                show this help
  -V, --version             show the version

MCP:
  HTTP endpoint:  http://127.0.0.1:{DEFAULT_MCP_PORT}/mcp
  Claude Code:    claude mcp add --transport http fcc-filler http://127.0.0.1:{DEFAULT_MCP_PORT}/mcp
"
    );
}

// ---------------------------------------------------------------- paths

pub fn home_dir() -> PathBuf {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn local_data_dir() -> PathBuf {
    if let Some(dir) = env::var_os("LOCALAPPDATA") {
        return PathBuf::from(dir);
    }
    if let Some(dir) = env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(dir);
    }
    home_dir().join(".local").join("share")
}

pub fn app_data_dir() -> PathBuf {
    local_data_dir().join("fcc-filler-app")
}

pub fn browser_profile() -> PathBuf {
    app_data_dir().join("browser-profile")
}

fn theme_path() -> PathBuf {
    app_data_dir().join("theme")
}

pub fn load_dark() -> bool {
    match fs::read_to_string(theme_path()) {
        Ok(text) => !text.trim().eq_ignore_ascii_case("light"),
        Err(_) => true,
    }
}

pub fn save_dark(dark: bool) {
    let path = theme_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, if dark { "dark" } else { "light" });
}

pub fn learn_url(opts: &Options) -> String {
    format!("https://www.freecodecamp.org/learn/{}", opts.superblock.trim_matches('/'))
}

pub fn repo_src(opts: &Options) -> PathBuf {
    opts.src.clone().unwrap_or_else(detect_src)
}

pub fn repo_root(opts: &Options) -> PathBuf {
    let src = repo_src(opts);
    if src.file_name().and_then(|n| n.to_str()) == Some("src") {
        src.parent().map(Path::to_path_buf).unwrap_or(src)
    } else {
        src
    }
}

fn detect_src() -> PathBuf {
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = env::current_exe() {
        if let Some(parent) = exe.parent() {
            starts.push(parent.to_path_buf());
        }
    }
    if let Ok(cwd) = env::current_dir() {
        starts.push(cwd);
    }
    for start in starts {
        let mut current: Option<&Path> = Some(start.as_path());
        while let Some(dir) = current {
            let src = dir.join("src");
            if src.join("fcc_filler").join("__init__.py").is_file() {
                return src;
            }
            if dir.join("fcc_filler").join("__init__.py").is_file() {
                return dir.to_path_buf();
            }
            current = dir.parent();
        }
    }
    if let Some(bundled) = crate::embedded_engine::extract() {
        return bundled;
    }
    PathBuf::from("src")
}

// ---------------------------------------------------------------- lookup

pub fn which(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    let mut extensions: Vec<String> = Vec::new();
    if Path::new(name).extension().is_some() {
        extensions.push(String::new());
    } else {
        let pathext = env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".to_string());
        extensions.push(String::new());
        for ext in pathext.split(';').filter(|e| !e.is_empty()) {
            extensions.push(ext.to_ascii_lowercase());
        }
    }
    for dir in env::split_paths(&path) {
        for ext in &extensions {
            let candidate = if ext.is_empty() {
                dir.join(name)
            } else {
                dir.join(format!("{name}{ext}"))
            };
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// A Chromium-based browser found on this machine.
#[derive(Clone, Debug)]
pub struct BrowserInfo {
    pub name: String,
    pub path: PathBuf,
    pub helium: bool,
}

/// Human name for a browser executable.
pub fn browser_label(path: &Path) -> String {
    let text = path.to_string_lossy().to_ascii_lowercase();
    let table = [
        ("helium", "Helium"),
        ("brave", "Brave"),
        ("vivaldi", "Vivaldi"),
        ("msedge", "Microsoft Edge"),
        ("microsoft-edge", "Microsoft Edge"),
        ("microsoft edge", "Microsoft Edge"),
        ("opera", "Opera"),
        ("chromium", "Chromium"),
        ("google-chrome", "Google Chrome"),
        ("google chrome", "Google Chrome"),
        ("chrome", "Google Chrome"),
    ];
    for (needle, label) in table {
        if text.contains(needle) {
            return label.to_string();
        }
    }
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Browser")
        .to_string()
}

fn push_browser(out: &mut Vec<BrowserInfo>, name: &str, path: PathBuf) {
    if !path.is_file() {
        return;
    }
    let canon = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
    let duplicate = out
        .iter()
        .any(|b| fs::canonicalize(&b.path).unwrap_or_else(|_| b.path.clone()) == canon);
    if duplicate {
        return;
    }
    out.push(BrowserInfo {
        name: name.to_string(),
        helium: name == "Helium",
        path,
    });
}

/// Every Chromium-based browser we can find, Helium first.
pub fn detect_browsers(opts: &Options) -> Vec<BrowserInfo> {
    let mut out: Vec<BrowserInfo> = Vec::new();
    let home = home_dir();

    // Windows install roots.
    let roots: Vec<PathBuf> = [
        env::var_os("ProgramFiles"),
        env::var_os("ProgramFiles(x86)"),
        env::var_os("LOCALAPPDATA"),
    ]
    .into_iter()
    .flatten()
    .map(PathBuf::from)
    .collect();

    struct Group {
        name: &'static str,
        windows: &'static [&'static str],
        unix: &'static [&'static str],
        mac: &'static [&'static str],
        path_names: &'static [&'static str],
    }

    let groups = [
        Group {
            name: "Helium",
            windows: &[
                r"Helium\Application\chrome.exe",
                r"Helium\Application\helium.exe",
                r"imput\Helium\Application\chrome.exe",
                r"imput\Helium\Application\helium.exe",
                r"Programs\Helium\helium.exe",
            ],
            unix: &[
                "/usr/bin/helium",
                "/usr/bin/helium-browser",
                "/usr/local/bin/helium",
                "/opt/helium/helium",
                "/opt/helium/chrome",
                "/opt/helium-browser/helium",
                "/opt/helium-browser/chrome",
                "/opt/Helium/helium",
            ],
            mac: &["/Applications/Helium.app/Contents/MacOS/Helium"],
            path_names: &["helium", "helium-browser"],
        },
        Group {
            name: "Google Chrome",
            windows: &[r"Google\Chrome\Application\chrome.exe"],
            unix: &[
                "/usr/bin/google-chrome",
                "/usr/bin/google-chrome-stable",
                "/opt/google/chrome/chrome",
            ],
            mac: &["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"],
            path_names: &["google-chrome", "google-chrome-stable", "chrome"],
        },
        Group {
            name: "Chromium",
            windows: &[r"Chromium\Application\chrome.exe"],
            unix: &[
                "/usr/bin/chromium",
                "/usr/bin/chromium-browser",
                "/snap/bin/chromium",
            ],
            mac: &["/Applications/Chromium.app/Contents/MacOS/Chromium"],
            path_names: &["chromium", "chromium-browser"],
        },
        Group {
            name: "Microsoft Edge",
            windows: &[r"Microsoft\Edge\Application\msedge.exe"],
            unix: &[
                "/usr/bin/microsoft-edge",
                "/usr/bin/microsoft-edge-stable",
                "/opt/microsoft/msedge/msedge",
            ],
            mac: &["/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"],
            path_names: &["msedge", "microsoft-edge", "microsoft-edge-stable"],
        },
        Group {
            name: "Brave",
            windows: &[r"BraveSoftware\Brave-Browser\Application\brave.exe"],
            unix: &[
                "/usr/bin/brave-browser",
                "/usr/bin/brave",
                "/opt/brave.com/brave/brave-browser",
            ],
            mac: &["/Applications/Brave Browser.app/Contents/MacOS/Brave Browser"],
            path_names: &["brave", "brave-browser"],
        },
        Group {
            name: "Vivaldi",
            windows: &[r"Vivaldi\Application\vivaldi.exe"],
            unix: &["/usr/bin/vivaldi", "/usr/bin/vivaldi-stable"],
            mac: &["/Applications/Vivaldi.app/Contents/MacOS/Vivaldi"],
            path_names: &["vivaldi", "vivaldi-stable"],
        },
        Group {
            name: "Opera",
            windows: &[r"Programs\Opera\opera.exe", r"Opera\opera.exe"],
            unix: &["/usr/bin/opera"],
            mac: &["/Applications/Opera.app/Contents/MacOS/Opera"],
            path_names: &["opera"],
        },
    ];

    // A browser given with --browser or FCC_BROWSER always comes first.
    if let Some(custom) = &opts.browser {
        push_browser(&mut out, &browser_label(custom), custom.clone());
    }

    for group in &groups {
        for root in &roots {
            for rel in group.windows {
                push_browser(&mut out, group.name, root.join(rel));
            }
        }
        for path in group.unix {
            push_browser(&mut out, group.name, PathBuf::from(path));
        }
        for path in group.mac {
            push_browser(&mut out, group.name, PathBuf::from(path));
            if let Some(rest) = path.strip_prefix("/Applications") {
                push_browser(
                    &mut out,
                    group.name,
                    home.join("Applications").join(rest.trim_start_matches('/')),
                );
            }
        }
        for name in group.path_names {
            if let Some(found) = which(name) {
                push_browser(&mut out, group.name, found);
            }
        }
    }

    // Helium also ships as an AppImage or an unpacked folder.
    for dir in [
        home.join("Applications"),
        home.join(".local").join("bin"),
        home.join("bin"),
        PathBuf::from("/opt"),
    ] {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !name.starts_with("helium") {
                continue;
            }
            let path = entry.path();
            if path.is_file() {
                push_browser(&mut out, "Helium", path);
            } else if path.is_dir() {
                for exe in ["helium", "chrome", "Helium"] {
                    push_browser(&mut out, "Helium", path.join(exe));
                }
            }
        }
    }

    // Helium first, then the order above.
    out.sort_by_key(|b| !b.helium);
    out
}

pub fn find_browser(opts: &Options) -> Option<PathBuf> {
    if let Some(path) = &opts.browser {
        if path.is_file() {
            return Some(path.clone());
        }
    }
    detect_browsers(opts).into_iter().next().map(|b| b.path)
}

fn browser_choice_path() -> PathBuf {
    app_data_dir().join("browser")
}

pub fn load_browser_choice() -> Option<PathBuf> {
    let text = fs::read_to_string(browser_choice_path()).ok()?;
    let path = PathBuf::from(text.trim());
    path.is_file().then_some(path)
}

pub fn save_browser_choice(path: &Path) {
    let file = browser_choice_path();
    if let Some(parent) = file.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(file, path.to_string_lossy().as_bytes());
}

/// Do not flash a console window for helper commands on Windows.
pub fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

pub fn find_browser_use() -> Option<PathBuf> {
    if let Some(found) = which("browser-use") {
        return Some(found);
    }
    let home = home_dir();
    let local = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let mut candidates = vec![
        home.join(".local").join("bin").join("browser-use.exe"),
        home.join(".local").join("bin").join("browser-use"),
        home.join(".cargo").join("bin").join("browser-use.exe"),
    ];
    if let Some(local) = local {
        candidates.push(local.join("uv").join("bin").join("browser-use.exe"));
        candidates.push(local.join("uv").join("bin").join("browser-use"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

pub fn join_paths(prefix: &Path, rest: Option<OsString>) -> OsString {
    let mut parts = vec![prefix.to_path_buf()];
    if let Some(rest) = rest {
        parts.extend(env::split_paths(&rest));
    }
    env::join_paths(parts)
        .map(Into::into)
        .unwrap_or_else(|_| prefix.as_os_str().to_os_string())
}

// ---------------------------------------------------------------- network

pub fn port_open(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(350)).is_ok()
}

pub fn wait_port(port: u16, timeout: Duration) -> bool {
    let end = Instant::now() + timeout;
    while Instant::now() < end {
        if port_open(port) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(350));
    }
    false
}

fn http_exchange(port: u16, request: &str) -> Result<String, String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream =
        TcpStream::connect_timeout(&addr, Duration::from_secs(3)).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    stream
        .write_all(request.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    stream.read_to_end(&mut out).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&out).to_string())
}

/// Open the course in a new tab of the already running remote-debug browser.
pub fn open_tab(opts: &Options) -> Result<(), String> {
    let url = learn_url(opts).replace(' ', "%20");
    let put = format!(
        "PUT /json/new?{url} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        opts.cdp_port
    );
    if let Ok(response) = http_exchange(opts.cdp_port, &put) {
        if response.starts_with("HTTP/1.1 200") || response.starts_with("HTTP/1.1 201") {
            return Ok(());
        }
    }
    let get = format!(
        "GET /json/new?{url} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        opts.cdp_port
    );
    match http_exchange(opts.cdp_port, &get) {
        Ok(response) if response.starts_with("HTTP/1.1 200") => Ok(()),
        Ok(response) => Err(format!(
            "the browser refused a new tab: {}",
            response.lines().next().unwrap_or("unknown response")
        )),
        Err(error) => Err(error),
    }
}

/// The page tabs the remote-debug browser reports, as (title, url).
pub fn cdp_tabs(port: u16) -> Vec<(String, String)> {
    let request = format!(
        "GET /json/list HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    );
    let Ok(response) = http_exchange(port, &request) else {
        return Vec::new();
    };
    let body = response
        .split_once("\r\n\r\n")
        .map(|(_, body)| body)
        .unwrap_or(&response);
    let (Some(start), Some(end)) = (body.find('['), body.rfind(']')) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&body[start..=end]) else {
        return Vec::new();
    };
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter(|item| item.get("type").and_then(|t| t.as_str()) == Some("page"))
                .map(|item| {
                    (
                        item.get("title")
                            .and_then(|t| t.as_str())
                            .unwrap_or("")
                            .to_string(),
                        item.get("url")
                            .and_then(|u| u.as_str())
                            .unwrap_or("")
                            .to_string(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Launch a Chromium-based browser with remote debugging and a dedicated profile.
pub fn launch_browser(opts: &Options) -> Result<(PathBuf, std::process::Child), String> {
    let exe = find_browser(opts).ok_or_else(|| {
        "no Chromium browser found. Install Helium, Chrome, Edge or Brave, or pass --browser <path>"
            .to_string()
    })?;
    let profile = browser_profile();
    fs::create_dir_all(&profile)
        .map_err(|e| format!("cannot create browser profile {}: {e}", profile.display()))?;

    let mut command = Command::new(&exe);
    command
        .arg(format!("--remote-debugging-port={}", opts.cdp_port))
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg("--remote-allow-origins=*")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--disable-session-crashed-bubble")
        .arg("--hide-crash-restore-bubble")
        .arg(learn_url(opts));
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());

    let child = command
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", exe.display()))?;
    Ok((exe, child))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_browsers() {
        assert_eq!(browser_label(Path::new("/opt/helium/helium")), "Helium");
        assert_eq!(
            browser_label(Path::new("/usr/bin/google-chrome-stable")),
            "Google Chrome"
        );
        assert_eq!(browser_label(Path::new("C:/x/msedge.exe")), "Microsoft Edge");
        assert_eq!(browser_label(Path::new("/usr/bin/brave-browser")), "Brave");
        assert_eq!(browser_label(Path::new("/usr/bin/weirdium")), "weirdium");
    }
}
