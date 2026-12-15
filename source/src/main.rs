//! fcc-filler-app: a desktop app for the fcc-filler engine.
//!
//! The app owns the remote-debug browser, the Python automation process and a
//! local MCP endpoint. The MCP client can start the run, read live progress and
//! answer the lab tasks the engine asks for.

use eframe::egui;

mod automation;
mod config;
mod embedded_engine;
mod mcp;
mod setup;
mod state;
mod theme;
mod ui;

use std::sync::Arc;
use std::time::Duration;

fn main() {
    let options = config::parse_args();

    if options.mcp_stdio {
        std::process::exit(mcp::stdio_bridge(options.mcp_port));
    }

    if !options.headless {
        hide_console();
    }

    let shared = state::new_shared(options.clone());

    match mcp::start_http(shared.clone(), options.mcp_port) {
        Ok(_) => {}
        Err(error) => {
            if options.headless {
                eprintln!("{error}");
                std::process::exit(1);
            }
            shared.lock().unwrap().mcp_error = Some(error);
        }
    }

    state::spawn_status_poller(shared.clone());

    if options.auto_start {
        if let Err(error) = automation::start(shared.clone()) {
            shared
                .lock()
                .unwrap()
                .set_toast(format!("error: {error}"));
        }
    }

    if options.headless {
        headless(shared, options);
    } else {
        desktop(shared);
    }
}

fn desktop(shared: state::Shared) {
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("fcc-filler")
            .with_inner_size([1180.0, 860.0])
            .with_min_inner_size([980.0, 720.0])
            .with_icon(Arc::new(icon())),
        centered: true,
        ..Default::default()
    };
    let result = eframe::run_native(
        "fcc-filler",
        native,
        Box::new(move |cc| Ok(Box::new(ui::App::new(cc, shared)))),
    );
    if let Err(error) = result {
        eprintln!("fcc-filler-app: cannot open the window: {error}");
    }
}

fn headless(shared: state::Shared, options: config::Options) {
    println!("fcc-filler-app {}", config::VERSION);
    println!("MCP endpoint: http://127.0.0.1:{}/mcp", options.mcp_port);
    println!(
        "browser: remote-debug port {}  |  course: {}",
        options.cdp_port, options.superblock
    );
    println!("press Ctrl+C to stop");
    let mut last = String::new();
    loop {
        std::thread::sleep(Duration::from_secs(2));
        let line = {
            let state = shared.lock().unwrap();
            let status = state.status.clone().unwrap_or_default();
            let current = if status.current.slug.is_empty() {
                "-".to_string()
            } else {
                status.current.slug.clone()
            };
            format!(
                "{} {}/{} current {} | agent {} | engine {}",
                if status.state.is_empty() {
                    "idle"
                } else {
                    &status.state
                },
                status.passed,
                status.total,
                current,
                if state.agent.online() {
                    "connected"
                } else {
                    "offline"
                },
                if state.run.running { "running" } else { "idle" }
            )
        };
        if line != last {
            println!("{line}");
            last = line;
        }
    }
}

/// Dark rounded tile with a green ring and tick, matching the in-app logo.
fn icon() -> egui::IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let c = (size as f32 - 1.0) / 2.0;
    // Tick segments, in pixels.
    let tick = [
        ((c - 13.0, c + 1.0), (c - 4.0, c + 11.0)),
        ((c - 4.0, c + 11.0), (c + 15.0, c - 10.0)),
    ];
    let dist = |px: f32, py: f32, a: (f32, f32), b: (f32, f32)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = (((px - a.0) * dx + (py - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        let (qx, qy) = (a.0 + t * dx, a.1 + t * dy);
        ((px - qx).powi(2) + (py - qy).powi(2)).sqrt()
    };
    for y in 0..size {
        for x in 0..size {
            let (px, py) = (x as f32, y as f32);
            let r = ((px - c).powi(2) + (py - c).powi(2)).sqrt();
            // Rounded-square mask.
            let (ax, ay) = ((px - c).abs() - (c - 12.0), (py - c).abs() - (c - 12.0));
            let outside = (ax.max(0.0).powi(2) + ay.max(0.0).powi(2)).sqrt() + ax.max(ay).min(0.0) - 12.0;
            let mut color = [0u8, 0, 0, 0];
            if outside <= 0.0 {
                color = [10, 12, 11, 255];
                let on_ring = (r - 24.0).abs() < 2.6;
                let on_tick = tick.iter().any(|(a, b)| dist(px, py, *a, *b) < 3.0);
                if on_ring || on_tick {
                    color = [52, 227, 64, 255];
                }
            }
            let index = ((y * size + x) * 4) as usize;
            rgba[index..index + 4].copy_from_slice(&color);
        }
    }
    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}

#[cfg(windows)]
fn hide_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn FreeConsole() -> i32;
    }
    unsafe {
        let _ = FreeConsole();
    }
}

#[cfg(not(windows))]
fn hide_console() {}
