//! Shared state, live status file model and the polling thread.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::TimeZone;
use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config::{self, Options};

pub type Shared = Arc<Mutex<AppState>>;

const MAX_PROCESS_LINES: usize = 300;
const AGENT_IDLE: Duration = Duration::from_secs(30 * 60);

// ---------------------------------------------------------------- status

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    pub superblock: String,
    pub state: String,
    pub started: f64,
    pub updated: f64,
    pub total: u64,
    pub passed: u64,
    pub totals: BTreeMap<String, u64>,
    pub done: BTreeMap<String, u64>,
    pub counts: BTreeMap<String, u64>,
    pub current: Current,
    pub site: Site,
    pub ai: Ai,
    pub blocks: Vec<Block>,
    pub recent: Vec<Recent>,
    pub checkpoints: Vec<Checkpoint>,
    pub events: Vec<Event>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Current {
    pub index: Option<i64>,
    pub slug: String,
    pub block: String,
    pub kind: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Site {
    pub passed: u64,
    pub total: u64,
    pub cert: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    pub backend: String,
    pub calls: u64,
    pub waiting: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Block {
    pub name: String,
    pub total: u64,
    pub done: u64,
    pub kind: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Recent {
    pub t: f64,
    pub index: i64,
    pub slug: String,
    pub status: String,
    pub kind: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Checkpoint {
    pub t: f64,
    pub text: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Event {
    pub t: f64,
    pub level: String,
    pub text: String,
}

// ---------------------------------------------------------------- runtime

#[derive(Clone, Debug)]
pub struct AgentState {
    pub last_seen: Option<Instant>,
    pub connected_at: Option<Instant>,
    pub client: String,
    pub version: String,
    pub protocol: String,
    pub requests: u64,
    pub tool_calls: u64,
    pub last_tool: String,
    pub sessions: HashMap<String, Instant>,
}

impl Default for AgentState {
    fn default() -> Self {
        Self {
            last_seen: None,
            connected_at: None,
            client: String::new(),
            version: String::new(),
            protocol: String::new(),
            requests: 0,
            tool_calls: 0,
            last_tool: String::new(),
            sessions: HashMap::new(),
        }
    }
}

impl AgentState {
    pub fn online(&self) -> bool {
        self.last_seen
            .map(|seen| seen.elapsed() < AGENT_IDLE)
            .unwrap_or(false)
    }

    pub fn ago(&self) -> String {
        match self.last_seen {
            None => "never".to_string(),
            Some(seen) => {
                let secs = seen.elapsed().as_secs();
                if secs < 3 {
                    "just now".to_string()
                } else if secs < 60 {
                    format!("{secs}s ago")
                } else if secs < 3600 {
                    format!("{}m ago", secs / 60)
                } else {
                    format!("{}h ago", secs / 3600)
                }
            }
        }
    }
}

/// One line of a checklist: waiting, working, done, needs a look, or failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Pending,
    Active,
    Done,
    Warn,
    Failed,
}

impl StepState {
    /// Finished one way or another (a warning does not block anything).
    pub fn finished(self) -> bool {
        matches!(self, StepState::Done | StepState::Warn | StepState::Failed)
    }
}

/// A dependency check shown on the setup screen.
#[derive(Clone, Debug)]
pub struct Check {
    pub id: &'static str,
    pub label: String,
    pub detail: String,
    pub hint: String,
    pub state: StepState,
    pub fixable: bool,
}

/// A launch step: browser, debug port, course tab, engine.
#[derive(Clone, Debug)]
pub struct PipeStep {
    pub id: &'static str,
    pub label: String,
    pub detail: String,
    pub state: StepState,
}

#[derive(Clone, Debug)]
pub struct RunState {
    pub running: bool,
    pub stopping: bool,
    pub pid: Option<u32>,
    pub started_at: Option<Instant>,
    pub started_epoch: f64,
    pub last_exit: Option<String>,
    pub last_error: Option<String>,
    pub log: VecDeque<String>,
}

impl Default for RunState {
    fn default() -> Self {
        Self {
            running: false,
            stopping: false,
            pid: None,
            started_at: None,
            started_epoch: 0.0,
            last_exit: None,
            last_error: None,
            log: VecDeque::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct BrowserState {
    pub port_open: bool,
    pub exe: Option<String>,
    pub error: Option<String>,
}

pub struct AppState {
    pub options: Options,
    pub status: Option<Status>,
    pub status_raw: Option<Value>,
    pub status_error: Option<String>,
    pub status_mtime: Option<SystemTime>,
    pub agent: AgentState,
    pub run: RunState,
    pub browser: BrowserState,
    pub mcp_error: Option<String>,
    pub repaint: Option<egui::Context>,
    pub toast: Option<(String, Instant)>,
    pub dark: bool,
    pub checks: Vec<Check>,
    pub checks_running: bool,
    pub browsers: Vec<config::BrowserInfo>,
    pub pipeline: Vec<PipeStep>,
}

impl AppState {
    /// Start a fresh launch checklist.
    pub fn pipe_init(&mut self, steps: Vec<(&'static str, String)>) {
        self.pipeline = steps
            .into_iter()
            .map(|(id, label)| PipeStep {
                id,
                label,
                detail: String::new(),
                state: StepState::Pending,
            })
            .collect();
        self.wake();
    }

    pub fn pipe_set(&mut self, id: &str, state: StepState, detail: impl Into<String>) {
        if let Some(step) = self.pipeline.iter_mut().find(|s| s.id == id) {
            step.state = state;
            step.detail = detail.into();
        }
        self.wake();
    }

    /// Mark the step that was in progress as failed (once).
    pub fn pipe_fail_active(&mut self, detail: &str) {
        if self.pipeline.iter().any(|s| s.state == StepState::Failed) {
            return;
        }
        let target = self
            .pipeline
            .iter()
            .position(|s| s.state == StepState::Active)
            .or_else(|| {
                self.pipeline
                    .iter()
                    .position(|s| s.state == StepState::Pending)
            });
        if let Some(index) = target {
            self.pipeline[index].state = StepState::Failed;
            self.pipeline[index].detail = detail.to_string();
        }
        self.wake();
    }

    pub fn wake(&self) {
        if let Some(ctx) = &self.repaint {
            ctx.request_repaint();
        }
    }

    pub fn set_toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now()));
    }

    pub fn push_log(&mut self, line: String) {
        if line.trim().is_empty() {
            return;
        }
        self.run.log.push_back(line);
        while self.run.log.len() > MAX_PROCESS_LINES {
            self.run.log.pop_front();
        }
    }

    pub fn agent_touch(
        &mut self,
        client: Option<&str>,
        version: Option<&str>,
        protocol: Option<&str>,
        session: Option<&str>,
        is_init: bool,
    ) {
        let now = Instant::now();
        self.agent.last_seen = Some(now);
        self.agent.requests += 1;
        if let Some(client) = client.filter(|c| !c.is_empty()) {
            self.agent.client = client.to_string();
        }
        if let Some(version) = version.filter(|v| !v.is_empty()) {
            self.agent.version = version.to_string();
        }
        if let Some(protocol) = protocol.filter(|p| !p.is_empty()) {
            self.agent.protocol = protocol.to_string();
        }
        if is_init {
            self.agent.connected_at = Some(now);
            let name = if self.agent.client.is_empty() {
                "MCP client".to_string()
            } else {
                self.agent.client.clone()
            };
            self.set_toast(format!("agent connected: {name}"));
        }
        if let Some(session) = session {
            self.agent.sessions.insert(session.to_string(), now);
        }
    }
}

pub fn new_shared(options: Options) -> Shared {
    let dark = config::load_dark();
    let port_open = config::port_open(options.cdp_port);
    Arc::new(Mutex::new(AppState {
        options,
        status: None,
        status_raw: None,
        status_error: None,
        status_mtime: None,
        agent: AgentState::default(),
        run: RunState::default(),
        browser: BrowserState {
            port_open,
            exe: None,
            error: None,
        },
        mcp_error: None,
        repaint: None,
        toast: None,
        dark,
        checks: Vec::new(),
        checks_running: false,
        browsers: Vec::new(),
        pipeline: Vec::new(),
    }))
}

// ---------------------------------------------------------------- status file

pub fn read_status(path: &Path) -> Result<(Value, Status), String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let raw: Value = serde_json::from_str(&text).map_err(|e| format!("invalid status JSON: {e}"))?;
    let status: Status =
        serde_json::from_value(raw.clone()).map_err(|e| format!("unexpected status shape: {e}"))?;
    Ok((raw, status))
}

pub fn spawn_status_poller(shared: Shared) {
    std::thread::spawn(move || {
        let mut tick: u64 = 0;
        loop {
            let (path, cdp_port) = {
                let state = shared.lock().unwrap();
                (state.options.status_path.clone(), state.options.cdp_port)
            };
            let repaint;
            {
                let mut state = shared.lock().unwrap();
                match read_status(&path) {
                    Ok((raw, status)) => {
                        state.status_raw = Some(raw);
                        state.status = Some(status);
                        state.status_error = None;
                        state.status_mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
                    }
                    Err(error) => {
                        if state.status.is_none() {
                            state.status_error = Some(error);
                        }
                    }
                }
                if tick % 4 == 0 {
                    state.browser.port_open = config::port_open(cdp_port);
                }
                repaint = state.repaint.clone();
            }
            if let Some(ctx) = repaint {
                ctx.request_repaint();
            }
            tick = tick.wrapping_add(1);
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

// ---------------------------------------------------------------- MCP summary

pub fn status_summary(shared: &Shared) -> String {
    let (
        status,
        run_running,
        run_pid,
        run_error,
        agent_online,
        agent_client,
        agent_version,
        agent_requests,
        agent_tools,
        agent_last_tool,
        status_file,
        browser_open,
    ) = {
        let state = shared.lock().unwrap();
        (
            state.status.clone().unwrap_or_default(),
            state.run.running,
            state.run.pid,
            state.run.last_error.clone(),
            state.agent.online(),
            state.agent.client.clone(),
            state.agent.version.clone(),
            state.agent.requests,
            state.agent.tool_calls,
            state.agent.last_tool.clone(),
            state.options.status_path.display().to_string(),
            state.browser.port_open,
        )
    };

    let kind = |name: &str| {
        json!({
            "done": status.done.get(name).copied().unwrap_or(0),
            "total": status.totals.get(name).copied().unwrap_or(0),
        })
    };
    let events: Vec<String> = status
        .events
        .iter()
        .rev()
        .take(12)
        .map(|event| format!("{} {}", event.level.to_uppercase(), event.text))
        .collect();
    let checkpoints: Vec<String> = status
        .checkpoints
        .iter()
        .rev()
        .take(3)
        .map(|checkpoint| checkpoint.text.clone())
        .collect();

    let body = json!({
        "state": if status.total == 0 { "idle".to_string() } else if status.state.is_empty() { "running".to_string() } else { status.state.clone() },
        "passed": status.passed,
        "total": status.total,
        "percent": if status.total == 0 { 0 } else { (status.passed * 100 / status.total) as u32 },
        "current": status.current,
        "site": status.site,
        "ai": status.ai,
        "kinds": {
            "mcq": kind("mcq"),
            "workshop": kind("workshop"),
            "lab": kind("lab"),
            "other": kind("other"),
        },
        "counts": status.counts,
        "blocks": status.blocks,
        "recent_events": events,
        "last_checkpoints": checkpoints,
        "run": {
            "running": run_running,
            "pid": run_pid,
            "last_error": run_error,
            "browser_open": browser_open,
        },
        "agent": {
            "connected": agent_online,
            "client": agent_client,
            "version": agent_version,
            "requests": agent_requests,
            "tool_calls": agent_tools,
            "last_tool": agent_last_tool,
        },
        "status_file": status_file,
    });
    serde_json::to_string_pretty(&body).unwrap_or_else(|_| "{}".to_string())
}

// ---------------------------------------------------------------- formatting

pub fn epoch_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0).floor() as u64;
    format!("{:02}:{:02}:{:02}", total / 3600, (total % 3600) / 60, total % 60)
}

pub fn hhmmss(t: f64) -> String {
    if t <= 0.0 {
        return "--:--:--".to_string();
    }
    chrono::Local
        .timestamp_opt(t as i64, 0)
        .single()
        .map(|time| time.format("%H:%M:%S").to_string())
        .unwrap_or_else(|| "--:--:--".to_string())
}

pub fn pct(done: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (done as f32 / total as f32).clamp(0.0, 1.0)
    }
}
