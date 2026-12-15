//! MCP server: Streamable HTTP endpoint plus a stdio bridge.
//!
//! Tools mirror the Python harness, but the browser and the automation are owned
//! by this app, so an MCP client can start, watch and answer the run.

use std::collections::HashMap;
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::automation;
use crate::state::{self, Shared};

static SESSION_SEQ: AtomicU64 = AtomicU64::new(1);

const INSTRUCTIONS: &str = "fcc-filler drives a logged-in freeCodeCamp browser. \
Call fcc_start to open the remote-debug Chromium and run the filler, then poll fcc_status. \
When a lab or the last step of a workshop needs code, fcc_list_tasks lists it, fcc_get_task returns \
instructions, tests, starter files and the workshop step log, and fcc_submit_solution sends the \
complete file contents back to the running automation.";

pub fn start_http(shared: Shared, port: u16) -> Result<u16, String> {
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|error| format!("cannot listen on 127.0.0.1:{port}: {error}"))?;
    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let shared = shared.clone();
                    thread::spawn(move || {
                        let _ = handle_connection(stream, shared);
                    });
                }
                Err(_) => continue,
            }
        }
    });
    Ok(port)
}

// ---------------------------------------------------------------- HTTP

struct HttpRequest {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn handle_connection(mut stream: TcpStream, shared: Shared) -> io::Result<()> {
    let request = match read_request(&mut stream)? {
        Some(request) => request,
        None => return Ok(()),
    };
    let mut extra: Vec<(String, String)> = Vec::new();
    let (status, body, content_type) = route(&shared, &request, &mut extra);
    respond(&mut stream, status, &body, content_type, &extra)
}

fn read_request(stream: &mut TcpStream) -> io::Result<Option<HttpRequest>> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 8192];
    let head_end = loop {
        if let Some(position) = find_header_end(&buffer) {
            break position;
        }
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            return Ok(None);
        }
        buffer.extend_from_slice(&chunk[..read]);
        if buffer.len() > 256 * 1024 {
            return Ok(None);
        }
    };

    let head = String::from_utf8_lossy(&buffer[..head_end]).to_string();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let target = parts.next().unwrap_or("/").to_string();

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }

    let length = headers
        .get("content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0)
        .min(4 * 1024 * 1024);
    let mut body = buffer[head_end..].to_vec();
    while body.len() < length {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    body.truncate(length);

    Ok(Some(HttpRequest {
        method,
        path: target,
        headers,
        body,
    }))
}

fn find_header_end(buffer: &[u8]) -> Option<usize> {
    buffer
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|position| position + 4)
}

fn route(
    shared: &Shared,
    request: &HttpRequest,
    extra: &mut Vec<(String, String)>,
) -> (u16, Vec<u8>, &'static str) {
    let path = request.path.split('?').next().unwrap_or("/");
    match (request.method.as_str(), path) {
        ("OPTIONS", _) => (204, Vec::new(), "text/plain"),
        ("GET", "/health") => {
            let (online, client, running, passed, total, pid) = {
                let state = shared.lock().unwrap();
                let status = state.status.clone().unwrap_or_default();
                (
                    state.agent.online(),
                    state.agent.client.clone(),
                    state.run.running,
                    status.passed,
                    status.total,
                    state.run.pid,
                )
            };
            let body = json!({
                "ok": true,
                "app": "fcc-filler-app",
                "version": env!("CARGO_PKG_VERSION"),
                "agent": {"connected": online, "client": client},
                "run": {"running": running, "pid": pid},
                "progress": {"passed": passed, "total": total},
                "mcp": "/mcp",
            })
            .to_string();
            (200, body.into_bytes(), "application/json")
        }
        ("GET", "/") => (
            200,
            b"fcc-filler-app\n\nMCP endpoint: POST http://127.0.0.1/mcp\nOpen the desktop app for live progress.\n".to_vec(),
            "text/plain; charset=utf-8",
        ),
        ("GET", _) => (
            405,
            json!({"error": "this MCP endpoint uses POST; GET is not supported"}).to_string().into_bytes(),
            "application/json",
        ),
        ("DELETE", "/mcp") => {
            let mut state = shared.lock().unwrap();
            state.agent.sessions.clear();
            state.agent.last_seen = None;
            state.agent.connected_at = None;
            state.set_toast("agent disconnected");
            if let Some(ctx) = state.repaint.clone() {
                ctx.request_repaint();
            }
            (204, Vec::new(), "text/plain")
        }
        ("POST", "/mcp") | ("POST", "/") => post_mcp(shared, request, extra),
        _ => (
            404,
            json!({"error": "not found"}).to_string().into_bytes(),
            "application/json",
        ),
    }
}

fn post_mcp(
    shared: &Shared,
    request: &HttpRequest,
    extra: &mut Vec<(String, String)>,
) -> (u16, Vec<u8>, &'static str) {
    let value: Value = match serde_json::from_slice(&request.body) {
        Ok(value) => value,
        Err(error) => {
            let body = json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": {"code": -32700, "message": format!("parse error: {error}")}
            })
            .to_string();
            return (400, body.into_bytes(), "application/json");
        }
    };

    let is_batch = value.is_array();
    let messages: Vec<Value> = if let Some(array) = value.as_array() {
        array.clone()
    } else {
        vec![value]
    };

    let mut session = request.headers.get("mcp-session-id").cloned();
    let mut new_session = None;
    let mut responses = Vec::new();
    for message in &messages {
        if let Some(response) = handle_message(shared, message, &mut session, &mut new_session) {
            responses.push(response);
        }
    }

    if let Some(session) = new_session {
        extra.push(("Mcp-Session-Id".to_string(), session));
    }

    if responses.is_empty() {
        (202, Vec::new(), "application/json")
    } else {
        let body = if is_batch {
            Value::Array(responses)
        } else {
            responses.remove(0)
        };
        (
            200,
            serde_json::to_vec(&body).unwrap_or_default(),
            "application/json",
        )
    }
}

fn respond(
    stream: &mut TcpStream,
    status: u16,
    body: &[u8],
    content_type: &str,
    extra: &[(String, String)],
) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        500 => "Internal Server Error",
        _ => "OK",
    };
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Headers: content-type, mcp-session-id, mcp-protocol-version, accept\r\n\
         Access-Control-Allow-Methods: POST, GET, DELETE, OPTIONS\r\n\
         Access-Control-Expose-Headers: mcp-session-id\r\n",
        body.len()
    );
    for (name, value) in extra {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

// ---------------------------------------------------------------- JSON-RPC

fn handle_message(
    shared: &Shared,
    message: &Value,
    session: &mut Option<String>,
    new_session: &mut Option<String>,
) -> Option<Value> {
    let id = message.get("id").cloned();
    let method = message.get("method").and_then(Value::as_str).unwrap_or_default();
    let params = message.get("params").cloned().unwrap_or_else(|| json!({}));
    let is_init = method == "initialize";
    let client = params
        .get("clientInfo")
        .and_then(|info| info.get("name"))
        .and_then(Value::as_str);
    let version = params
        .get("clientInfo")
        .and_then(|info| info.get("version"))
        .and_then(Value::as_str);
    let protocol = params.get("protocolVersion").and_then(Value::as_str);

    {
        let mut state = shared.lock().unwrap();
        state.agent_touch(client, version, protocol, session.as_deref(), is_init);
        if is_init {
            let session_id = format!(
                "{}-{}",
                std::process::id(),
                SESSION_SEQ.fetch_add(1, Ordering::Relaxed)
            );
            state
                .agent
                .sessions
                .insert(session_id.clone(), Instant::now());
            *new_session = Some(session_id.clone());
            *session = Some(session_id);
        } else if let Some(session_id) = session.as_deref() {
            state
                .agent
                .sessions
                .insert(session_id.to_string(), Instant::now());
        }
        if let Some(ctx) = state.repaint.clone() {
            ctx.request_repaint();
        }
    }

    if id.is_none() {
        return None;
    }

    let result: Result<Value, (i64, String)> = match method {
        "initialize" => {
            let requested = protocol.unwrap_or("2025-06-18");
            Ok(json!({
                "protocolVersion": requested,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {
                    "name": "fcc-filler",
                    "version": env!("CARGO_PKG_VERSION")
                },
                "instructions": INSTRUCTIONS
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tool_specs()})),
        "tools/call" => tools_call(shared, &params),
        "resources/list" => Ok(json!({"resources": []})),
        "resources/templates/list" => Ok(json!({"resourceTemplates": []})),
        "prompts/list" => Ok(json!({"prompts": []})),
        "logging/setLevel" => Ok(json!({})),
        "completion/complete" => Ok(json!({
            "completion": {"values": [], "total": 0, "hasMore": false}
        })),
        other => Err((-32601, format!("method not found: {other}"))),
    };

    let id = id.unwrap_or(Value::Null);
    Some(match result {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err((code, message)) => {
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
        }
    })
}

fn tool_specs() -> Value {
    json!([
        {
            "name": "fcc_status",
            "description": "Live progress of the freeCodeCamp run: passed steps, current step, per-kind and per-block progress, dashboard checkpoints, AI activity and the agent connection state.",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "fcc_start",
            "description": "Open a Chromium browser with remote debugging on freeCodeCamp and start the filler automation.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "mode": {"type": "string", "enum": ["all", "quizzes", "workshops", "labs"]},
                    "resume": {"type": "boolean"},
                    "superblock": {"type": "string"}
                }
            }
        },
        {
            "name": "fcc_stop",
            "description": "Stop the running filler automation (the browser stays open).",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "fcc_open_browser",
            "description": "Open the remote-debug browser on the freeCodeCamp course without starting a run.",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "fcc_list_tasks",
            "description": "Steps waiting for AI-written code: labs and the last step of workshops.",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "fcc_get_task",
            "description": "One waiting task: instructions, tests, starter files and the workshop step log.",
            "inputSchema": {
                "type": "object",
                "properties": {"id": {"type": "string"}},
                "required": ["id"]
            }
        },
        {
            "name": "fcc_submit_solution",
            "description": "Submit complete file contents for a waiting task. The running automation picks them up.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": {"type": "string"},
                    "files": {
                        "type": "object",
                        "additionalProperties": {"type": "string"}
                    }
                },
                "required": ["id", "files"]
            }
        },
        {
            "name": "fcc_app_status",
            "description": "Desktop app state: agent connection, engine process, browser port, MCP endpoint and file paths.",
            "inputSchema": {"type": "object", "properties": {}}
        }
    ])
}

fn tools_call(shared: &Shared, params: &Value) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or((-32602, "missing tool name".to_string()))?;
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    {
        let mut state = shared.lock().unwrap();
        state.agent.tool_calls += 1;
        state.agent.last_tool = name.to_string();
        if let Some(ctx) = state.repaint.clone() {
            ctx.request_repaint();
        }
    }

    let result: Result<String, String> = match name {
        "fcc_status" => Ok(state::status_summary(shared)),
        "fcc_start" => {
            if let Some(mode) = args.get("mode").and_then(Value::as_str) {
                if !matches!(mode, "all" | "quizzes" | "workshops" | "labs") {
                    return Ok(tool_result(
                        "mode must be one of: all, quizzes, workshops, labs".to_string(),
                        true,
                    ));
                }
                shared.lock().unwrap().options.mode = mode.to_string();
            }
            if let Some(resume) = args.get("resume").and_then(Value::as_bool) {
                shared.lock().unwrap().options.resume = resume;
            }
            if let Some(superblock) = args.get("superblock").and_then(Value::as_str) {
                if !superblock.trim().is_empty() {
                    shared.lock().unwrap().options.superblock = superblock.trim().to_string();
                }
            }
            automation::start(shared.clone())
        }
        "fcc_stop" => automation::stop(shared),
        "fcc_open_browser" => {
            let shared = shared.clone();
            thread::spawn(move || {
                let _ = automation::open_browser(&shared);
            });
            Ok("opening the remote-debug browser".to_string())
        }
        "fcc_list_tasks" => list_tasks(shared),
        "fcc_get_task" => get_task(shared, &args),
        "fcc_submit_solution" => submit_solution(shared, &args),
        "fcc_app_status" => Ok(app_status(shared)),
        other => Err(format!("unknown tool: {other}")),
    };

    Ok(match result {
        Ok(text) => tool_result(text, false),
        Err(error) => tool_result(error, true),
    })
}

fn tool_result(text: String, is_error: bool) -> Value {
    json!({
        "content": [{"type": "text", "text": text}],
        "isError": is_error
    })
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id != "."
        && id != ".."
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn ai_dirs(shared: &Shared) -> (std::path::PathBuf, std::path::PathBuf) {
    let root = shared.lock().unwrap().options.ai_dir.clone();
    (root.join("inbox"), root.join("outbox"))
}

fn list_tasks(shared: &Shared) -> Result<String, String> {
    let (inbox, _) = ai_dirs(shared);
    let mut items = Vec::new();
    if let Ok(entries) = fs::read_dir(&inbox) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let id = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or_default()
                .to_string();
            if !valid_id(&id) {
                continue;
            }
            let value: Value = fs::read_to_string(&path)
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or(Value::Null);
            let field = |name: &str| {
                value
                    .get(name)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string()
            };
            items.push(json!({
                "id": id,
                "block": field("block"),
                "slug": field("slug"),
                "kind": field("kind"),
                "title": field("title"),
                "last_step_of_workshop": value.get("last_step_of_workshop").and_then(Value::as_bool).unwrap_or(false),
            }));
        }
    }
    items.sort_by(|a, b| {
        a.get("id")
            .and_then(Value::as_str)
            .cmp(&b.get("id").and_then(Value::as_str))
    });
    serde_json::to_string_pretty(&items).map_err(|error| error.to_string())
}

fn get_task(shared: &Shared, args: &Value) -> Result<String, String> {
    let id = args
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing id".to_string())?;
    if !valid_id(id) {
        return Err(format!("invalid task id: {id}"));
    }
    let (inbox, _) = ai_dirs(shared);
    let path = inbox.join(format!("{id}.json"));
    fs::read_to_string(&path).map_err(|_| format!("no such task: {id}"))
}

fn submit_solution(shared: &Shared, args: &Value) -> Result<String, String> {
    let id = args
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing id".to_string())?;
    if !valid_id(id) {
        return Err(format!("invalid task id: {id}"));
    }
    let files = args
        .get("files")
        .and_then(Value::as_object)
        .ok_or_else(|| "files must be an object of file name -> content".to_string())?;
    for (name, content) in files {
        if !content.is_string() {
            return Err(format!("file {name} is not a string"));
        }
    }
    let (inbox, outbox) = ai_dirs(shared);
    if let Some(expected) = fs::read_to_string(inbox.join(format!("{id}.json")))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|task| task.get("files").and_then(Value::as_object).cloned())
    {
        let unknown: Vec<&str> = files
            .keys()
            .filter(|name| !expected.contains_key(*name))
            .map(String::as_str)
            .collect();
        if !unknown.is_empty() {
            let expected: Vec<&str> = expected.keys().map(String::as_str).collect();
            return Err(format!(
                "unknown file(s): {}. this task expects: {}",
                unknown.join(", "),
                expected.join(", ")
            ));
        }
    }
    fs::create_dir_all(&outbox)
        .map_err(|error| format!("cannot create {}: {error}", outbox.display()))?;
    let body = serde_json::to_vec(&Value::Object(files.clone()))
        .map_err(|error| error.to_string())?;
    fs::write(outbox.join(format!("{id}.json")), body)
        .map_err(|error| format!("cannot write the solution: {error}"))?;
    Ok(format!(
        "accepted {id}: {} file(s) — the automation picks them up",
        files.len()
    ))
}

fn app_status(shared: &Shared) -> String {
    let state = shared.lock().unwrap();
    let body = json!({
        "app": "fcc-filler-app",
        "version": env!("CARGO_PKG_VERSION"),
        "agent": {
            "connected": state.agent.online(),
            "client": state.agent.client,
            "version": state.agent.version,
            "protocol": state.agent.protocol,
            "requests": state.agent.requests,
            "tool_calls": state.agent.tool_calls,
            "last_tool": state.agent.last_tool,
            "last_seen": state.agent.ago(),
            "sessions": state.agent.sessions.len(),
        },
        "run": {
            "running": state.run.running,
            "pid": state.run.pid,
            "last_exit": state.run.last_exit,
            "last_error": state.run.last_error,
        },
        "browser": {
            "remote_debug_port": state.options.cdp_port,
            "port_open": state.browser.port_open,
            "executable": state.browser.exe,
            "profile": crate::config::browser_profile().display().to_string(),
        },
        "mcp": {
            "http": format!("http://127.0.0.1:{}/mcp", state.options.mcp_port),
            "stdio": "fcc-filler-app --mcp-stdio",
            "error": state.mcp_error,
        },
        "paths": {
            "status": state.options.status_path.display().to_string(),
            "log": state.options.log_path.display().to_string(),
            "ai_inbox": state.options.ai_dir.join("inbox").display().to_string(),
            "ai_outbox": state.options.ai_dir.join("outbox").display().to_string(),
            "python_src": crate::config::repo_src(&state.options).display().to_string(),
        }
    });
    serde_json::to_string_pretty(&body).unwrap_or_else(|_| "{}".to_string())
}

// ---------------------------------------------------------------- stdio bridge

/// Bridge newline-delimited stdio MCP to the app's HTTP endpoint.
pub fn stdio_bridge(port: u16) -> i32 {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(_) => break,
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match post_json(port, line) {
            Ok(body) if !body.is_empty() => {
                let _ = writeln!(stdout, "{}", body.trim());
                let _ = stdout.flush();
            }
            Ok(_) => {}
            Err(error) => {
                let id = serde_json::from_str::<Value>(line)
                    .ok()
                    .and_then(|value| value.get("id").cloned());
                if let Some(id) = id {
                    let body = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": {
                            "code": -32000,
                            "message": format!("fcc-filler-app is not reachable on 127.0.0.1:{port} ({error}). Start the desktop app first.")
                        }
                    });
                    let _ = writeln!(stdout, "{body}");
                    let _ = stdout.flush();
                }
            }
        }
    }
    0
}

fn post_json(port: u16, body: &str) -> Result<String, String> {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(3))
        .map_err(|error| error.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(120)))
        .map_err(|error| error.to_string())?;
    let request = format!(
        "POST /mcp HTTP/1.1\r\n\
         Host: 127.0.0.1:{port}\r\n\
         Content-Type: application/json\r\n\
         Accept: application/json, text/event-stream\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|error| error.to_string())?;
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .map_err(|error| error.to_string())?;
    let text = String::from_utf8_lossy(&response);
    let Some(split) = text.find("\r\n\r\n") else {
        return Err("bad HTTP response".to_string());
    };
    let head = &text[..split];
    let body = &text[split + 4..];
    if head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.1 202") {
        Ok(body.trim().to_string())
    } else {
        Err(format!(
            "HTTP {}",
            head.lines().next().unwrap_or("unknown response")
        ))
    }
}
