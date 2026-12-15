//! Browser launch, Python engine process and stop handling.

use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::{self, Options};
use crate::state::{Shared, StepState};

/// Start the browser and the Python filler. Returns as soon as the worker starts.
pub fn start(shared: Shared) -> Result<String, String> {
    let options = {
        let state = shared.lock().unwrap();
        state.options.clone()
    };
    {
        let mut state = shared.lock().unwrap();
        if state.run.running {
            return Err("a run is already in progress".to_string());
        }
        state.run.running = true;
        state.run.stopping = false;
        state.run.started_at = Some(Instant::now());
        state.run.started_epoch = crate::state::epoch_now();
        state.run.last_error = None;
        state.run.last_exit = None;
        state.run.pid = None;
        state.run.log.clear();
        let name = browser_name(&options);
        let port = options.cdp_port;
        state.pipe_init(vec![
            ("browser", format!("Open {name} with remote debugging")),
            ("port", format!("Debug port {port} ready")),
            ("course", "freeCodeCamp course open".to_string()),
            ("engine", "Automation engine running".to_string()),
        ]);
        if let Some(ctx) = state.repaint.clone() {
            ctx.request_repaint();
        }
    }
    let worker = shared.clone();
    thread::spawn(move || run_worker(worker, options));
    Ok("starting the remote-debug browser and the fcc-filler engine".to_string())
}

pub fn open_browser(shared: &Shared) -> Result<String, String> {
    {
        let mut state = shared.lock().unwrap();
        let name = browser_name(&state.options);
        let port = state.options.cdp_port;
        state.pipe_init(vec![
            ("browser", format!("Open {name} with remote debugging")),
            ("port", format!("Debug port {port} ready")),
            ("course", "freeCodeCamp course open".to_string()),
        ]);
    }
    ensure_browser(shared, true)
}

fn browser_name(options: &Options) -> String {
    config::find_browser(options)
        .map(|path| config::browser_label(&path))
        .unwrap_or_else(|| "browser".to_string())
}

pub fn stop(shared: &Shared) -> Result<String, String> {
    let pid = {
        let state = shared.lock().unwrap();
        if !state.run.running {
            return Err("nothing is running".to_string());
        }
        state.run.pid
    };
    let Some(pid) = pid else {
        return Err("the engine process is not started yet".to_string());
    };
    shared.lock().unwrap().run.stopping = true;
    kill_tree(pid);
    let mut state = shared.lock().unwrap();
    state.set_toast(format!("stopping automation (pid {pid})"));
    if let Some(ctx) = state.repaint.clone() {
        ctx.request_repaint();
    }
    Ok(format!("stopping pid {pid}"))
}

/// Make sure a Chromium with the remote-debug port is open, and the course tab is there.
pub fn ensure_browser(shared: &Shared, open_url: bool) -> Result<String, String> {
    let options = {
        let state = shared.lock().unwrap();
        state.options.clone()
    };
    let name = browser_name(&options);
    pipe(shared, "browser", StepState::Active, format!("starting {name}"));

    if config::port_open(options.cdp_port) {
        pipe(shared, "browser", StepState::Done, "already running");
        pipe(
            shared,
            "port",
            StepState::Done,
            format!("127.0.0.1:{}", options.cdp_port),
        );
        if open_url && options.open_browser {
            let _ = config::open_tab(&options);
        }
        wait_course(shared, &options, open_url);
        let mut state = shared.lock().unwrap();
        state.browser.port_open = true;
        state.browser.error = None;
        return Ok(format!(
            "browser already listening on 127.0.0.1:{}",
            options.cdp_port
        ));
    }

    let (exe, _child) = match config::launch_browser(&options) {
        Ok(started) => started,
        Err(error) => {
            pipe(shared, "browser", StepState::Failed, error.clone());
            return Err(error);
        }
    };
    {
        let mut state = shared.lock().unwrap();
        state.browser.exe = Some(exe.display().to_string());
        state.browser.error = None;
        state.pipe_set("browser", StepState::Done, config::browser_label(&exe));
        state.pipe_set("port", StepState::Active, "waiting for the browser");
        state.set_toast("waiting for the remote-debug port...");
    }

    if config::wait_port(options.cdp_port, Duration::from_secs(40)) {
        {
            let mut state = shared.lock().unwrap();
            state.browser.port_open = true;
            state.browser.error = None;
            state.pipe_set(
                "port",
                StepState::Done,
                format!("127.0.0.1:{}", options.cdp_port),
            );
        }
        wait_course(shared, &options, open_url);
        shared.lock().unwrap().set_toast(format!(
            "browser ready on 127.0.0.1:{}. Sign in to freeCodeCamp if needed",
            options.cdp_port
        ));
        return Ok(format!("browser started on 127.0.0.1:{}", options.cdp_port));
    }

    let message = format!(
        "{} started, but port {} did not open. Close other windows that use the app browser profile, then retry.",
        exe.display(),
        options.cdp_port
    );
    let mut state = shared.lock().unwrap();
    state.browser.error = Some(message.clone());
    state.pipe_set("port", StepState::Failed, "the port did not open");
    state.set_toast("browser did not open the remote-debug port");
    Err(message)
}

/// Wait until the remote-debug browser really shows a freeCodeCamp tab.
fn wait_course(shared: &Shared, options: &Options, open_url: bool) {
    if !open_url || !options.open_browser {
        pipe(shared, "course", StepState::Done, "skipped");
        return;
    }
    pipe(shared, "course", StepState::Active, "opening freeCodeCamp");
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        let open = config::cdp_tabs(options.cdp_port)
            .iter()
            .any(|(_, url)| url.contains("freecodecamp.org"));
        if open {
            pipe(shared, "course", StepState::Done, config::learn_url(options));
            return;
        }
        thread::sleep(Duration::from_millis(500));
    }
    pipe(
        shared,
        "course",
        StepState::Warn,
        "tab not confirmed, continuing",
    );
}

fn pipe(shared: &Shared, id: &str, state: StepState, detail: impl Into<String>) {
    shared.lock().unwrap().pipe_set(id, state, detail);
}

fn run_worker(shared: Shared, options: Options) {
    let browser = match ensure_browser(&shared, true) {
        Ok(message) => message,
        Err(error) => {
            fail(&shared, error);
            return;
        }
    };
    push(&shared, format!("browser: {browser}"));
    pipe(&shared, "engine", StepState::Active, "checking the engine");

    let browser_use = config::find_browser_use();
    if browser_use.is_none() {
        fail(
            &shared,
            "browser-use is not installed. Run: uv tool install browser-use==1.0.12".to_string(),
        );
        return;
    }

    let src = config::repo_src(&options);
    let root = config::repo_root(&options);
    if !src.join("fcc_filler").join("__init__.py").is_file() {
        fail(
            &shared,
            format!(
                "fcc-filler sources not found at {}. Run the app from the project folder or pass --src <path>.",
                src.display()
            ),
        );
        return;
    }

    let mut command = Command::new(&options.python);
    command
        .arg("-m")
        .arg("fcc_filler")
        .arg("run")
        .arg("--ai")
        .arg("mcp")
        .arg("--superblock")
        .arg(&options.superblock)
        .arg("--log")
        .arg(&options.log_path)
        .arg("--mode")
        .arg(&options.mode);
    if options.resume {
        command.arg("--resume");
    }
    command
        .current_dir(&root)
        .env("PYTHONPATH", config::join_paths(&src, std::env::var_os("PYTHONPATH")))
        .env(
            "BU_CDP_URL",
            format!("http://127.0.0.1:{}", options.cdp_port),
        )
        .env("PYTHONUNBUFFERED", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(browser_use) = &browser_use {
        if let Some(dir) = browser_use.parent() {
            command.env("PATH", config::join_paths(dir, std::env::var_os("PATH")));
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            fail(
                &shared,
                format!(
                    "cannot start the Python engine ({} -m fcc_filler): {error}",
                    options.python
                ),
            );
            return;
        }
    };

    let pid = child.id();
    {
        let mut state = shared.lock().unwrap();
        state.run.pid = Some(pid);
        state.run.last_error = None;
        state.pipe_set("engine", StepState::Done, format!("pid {pid}"));
        state.set_toast(format!("automation running (pid {pid})"));
        if let Some(ctx) = state.repaint.clone() {
            ctx.request_repaint();
        }
    }

    if let Some(stdout) = child.stdout.take() {
        spawn_reader(shared.clone(), stdout, "");
    }
    if let Some(stderr) = child.stderr.take() {
        spawn_reader(shared.clone(), stderr, "ERR ");
    }

    let code = child.wait();
    let mut state = shared.lock().unwrap();
    state.run.running = false;
    state.run.pid = None;
    let exit = match &code {
        Ok(status) => format!(
            "exit {}",
            status
                .code()
                .map(|code| code.to_string())
                .unwrap_or_else(|| "signal".to_string())
        ),
        Err(error) => format!("wait failed: {error}"),
    };
    state.run.last_exit = Some(exit.clone());
    if state.run.stopping {
        state.run.stopping = false;
        state.pipe_set("engine", StepState::Warn, "stopped by you");
        state.set_toast("automation stopped");
    } else if !matches!(&code, Ok(status) if status.success()) {
        state.run.last_error = Some(format!("automation {exit}, see the process output"));
        state.pipe_set("engine", StepState::Failed, exit.clone());
        state.set_toast("automation exited with an error");
    } else {
        state.set_toast("automation finished");
    }
    state.push_log(format!("--- engine {exit} ---"));
    if let Some(ctx) = state.repaint.clone() {
        ctx.request_repaint();
    }
}

fn spawn_reader(shared: Shared, pipe: impl Read + Send + 'static, prefix: &'static str) {
    thread::spawn(move || {
        let reader = BufReader::new(pipe);
        for line in reader.lines().map_while(Result::ok) {
            let mut state = shared.lock().unwrap();
            state.push_log(format!("{prefix}{line}"));
            if let Some(ctx) = state.repaint.clone() {
                ctx.request_repaint();
            }
        }
    });
}

fn push(shared: &Shared, line: String) {
    let mut state = shared.lock().unwrap();
    state.push_log(line);
    if let Some(ctx) = state.repaint.clone() {
        ctx.request_repaint();
    }
}

fn fail(shared: &Shared, error: String) {
    let mut state = shared.lock().unwrap();
    state.run.running = false;
    state.run.pid = None;
    state.run.last_error = Some(error.clone());
    state.pipe_fail_active(&error);
    state.push_log(format!("ERR {error}"));
    state.set_toast(format!("error: {error}"));
    if let Some(ctx) = state.repaint.clone() {
        ctx.request_repaint();
    }
}

fn kill_tree(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(0x0800_0000)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .status();
        let _ = Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
    }
}
