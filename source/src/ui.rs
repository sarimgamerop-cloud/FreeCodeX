//! Screens: splash, dependency check, browser picker, live progress.

use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Frame, Id, Layout, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, TextEdit, Ui, UiBuilder, Vec2,
};

use crate::automation;
use crate::config::{self, BrowserInfo};
use crate::setup;
use crate::state::{
    self, AgentState, BrowserState, Block, Check, PipeStep, RunState, Shared, Status, StepState,
};
use crate::theme::{
    apply_style, badge, caption, card, chip, ease_out, fit_text, font, glow_bar, mono,
    paint_backdrop, paint_logo, paint_status, pill_button, progress_ring, status_icon, with_alpha,
    Btn, Theme,
};

const SPLASH_SECONDS: f32 = 2.8;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Splash,
    Checks,
    Browser,
    Run,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Events,
    Repair,
    Agent,
    Output,
}

pub struct App {
    shared: Shared,
    dark: bool,
    screen: Screen,
    splash_start: Option<f64>,
    checks_started: bool,
    auto_advance_at: Option<f64>,
    browser_default_set: bool,
    manual_path: String,
    details_open: bool,
    tab: Tab,
    last_block: String,
    scroll_to_current: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, shared: Shared) -> Self {
        let (dark, splash) = {
            let mut state = shared.lock().unwrap();
            state.repaint = Some(cc.egui_ctx.clone());
            (state.dark, state.options.splash)
        };
        apply_style(&cc.egui_ctx, &Theme::new(dark));
        Self {
            shared,
            dark,
            screen: if splash { Screen::Splash } else { Screen::Checks },
            splash_start: None,
            checks_started: false,
            auto_advance_at: None,
            browser_default_set: false,
            manual_path: String::new(),
            details_open: false,
            tab: Tab::Events,
            last_block: String::new(),
            scroll_to_current: false,
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut Ui, _frame: &mut eframe::Frame) {
        let snap = Snapshot::take(&self.shared);
        let t = Theme::new(snap.dark);
        if snap.dark != self.dark {
            self.dark = snap.dark;
            apply_style(root.ctx(), &t);
        }
        let now = root.input(|i| i.time);
        root.ctx().request_repaint_after(Duration::from_millis(250));

        // A run started elsewhere (MCP agent, --auto-start) takes us to the progress view.
        if snap.run.running && self.screen != Screen::Run && self.screen != Screen::Splash {
            self.screen = Screen::Run;
        }

        egui::CentralPanel::default()
            .frame(Frame::new().fill(t.bg))
            .show(root, |ui| {
                paint_backdrop(ui, &t, ui.max_rect());
                if self.screen == Screen::Splash {
                    self.splash(ui, &t, &snap, now);
                    return;
                }
                self.header(ui, &t, &snap);
                Frame::new()
                    .inner_margin(Margin::symmetric(32, 6))
                    .show(ui, |ui| match self.screen {
                        Screen::Checks => self.screen_checks(ui, &t, &snap, now),
                        Screen::Browser => self.screen_browser(ui, &t, &snap),
                        Screen::Run => self.screen_run(ui, &t, &snap),
                        Screen::Splash => {}
                    });
            });

        self.toast(root.ctx(), &t, &snap);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = automation::stop(&self.shared);
    }
}

// ================================================================ splash

impl App {
    fn splash(&mut self, ui: &mut Ui, t: &Theme, snap: &Snapshot, now: f64) {
        let start = *self.splash_start.get_or_insert(now);
        let el = (now - start) as f32;
        ui.ctx().request_repaint();

        let rect = ui.max_rect();
        let c = rect.center() + Vec2::new(0.0, -50.0);

        let k = ease_out(el / 1.5);
        paint_logo(ui.painter(), t, c, 132.0, k);

        // Wordmark, letter by letter.
        let title_alpha = ((el - 0.9) / 0.5).clamp(0.0, 1.0);
        if title_alpha > 0.0 {
            let f = font(34.0);
            let text = "FCC FILLER";
            let spacing = 7.0;
            let widths: Vec<f32> = text
                .chars()
                .map(|ch| {
                    ui.painter()
                        .layout_no_wrap(ch.to_string(), f.clone(), t.fg)
                        .size()
                        .x
                })
                .collect();
            let total: f32 = widths.iter().sum::<f32>() + spacing * (widths.len() as f32 - 1.0);
            let mut x = c.x - total / 2.0;
            let y = c.y + 112.0 + (1.0 - ease_out(title_alpha)) * 8.0;
            for (ch, w) in text.chars().zip(&widths) {
                ui.painter().text(
                    Pos2::new(x, y),
                    Align2::LEFT_CENTER,
                    ch,
                    f.clone(),
                    with_alpha(t.fg, (title_alpha * 255.0) as u8),
                );
                x += w + spacing;
            }
        }
        let tag_alpha = ((el - 1.3) / 0.5).clamp(0.0, 1.0);
        if tag_alpha > 0.0 {
            ui.painter().text(
                Pos2::new(c.x, c.y + 150.0),
                Align2::CENTER_CENTER,
                "freeCodeCamp automation",
                font(15.0),
                with_alpha(t.dim, (tag_alpha * 255.0) as u8),
            );
        }

        // Loading bar and what it is "doing".
        let progress = (el / (SPLASH_SECONDS - 0.3)).clamp(0.0, 1.0);
        let bar = Rect::from_center_size(
            Pos2::new(c.x, rect.bottom() - 150.0),
            Vec2::new(320.0, 8.0),
        );
        ui.scope_builder(UiBuilder::new().max_rect(bar), |ui| {
            glow_bar(ui, t, "splash", progress, Vec2::new(320.0, 8.0));
        });
        let message = match progress {
            p if p < 0.3 => "Starting up",
            p if p < 0.6 => "Loading the engine",
            p if p < 0.85 => "Looking for browsers",
            _ => "Ready",
        };
        ui.painter().text(
            Pos2::new(c.x, bar.bottom() + 22.0),
            Align2::CENTER_CENTER,
            message,
            font(13.0),
            t.dim,
        );
        ui.painter().text(
            Pos2::new(c.x, rect.bottom() - 30.0),
            Align2::CENTER_CENTER,
            format!("v{}", config::VERSION),
            font(12.0),
            t.faint,
        );

        // Fade out, then move on.
        let fade = ((el - (SPLASH_SECONDS - 0.35)) / 0.35).clamp(0.0, 1.0);
        if fade > 0.0 {
            ui.painter()
                .rect_filled(rect, 0.0, with_alpha(t.bg, (fade * 255.0) as u8));
        }
        let skip = ui.input(|i| {
            i.pointer.any_click()
                || i.key_pressed(egui::Key::Enter)
                || i.key_pressed(egui::Key::Space)
                || i.key_pressed(egui::Key::Escape)
        });
        if el >= SPLASH_SECONDS || skip {
            self.screen = if snap.run.running {
                Screen::Run
            } else {
                Screen::Checks
            };
        }
    }
}

// ================================================================ header

impl App {
    fn stage(&self) -> usize {
        match self.screen {
            Screen::Splash | Screen::Checks => 0,
            Screen::Browser => 1,
            Screen::Run => 2,
        }
    }

    fn header(&mut self, ui: &mut Ui, t: &Theme, snap: &Snapshot) {
        ui.add_space(14.0);
        let width = ui.available_width() - 64.0;
        let (row, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 50.0),
            Sense::hover(),
        );
        let row = Rect::from_min_size(row.min + Vec2::new(32.0, 0.0), Vec2::new(width, 50.0));

        // Brand.
        paint_logo(ui.painter(), t, Pos2::new(row.left() + 20.0, row.center().y), 34.0, 1.0);
        ui.painter().text(
            Pos2::new(row.left() + 46.0, row.center().y - 7.0),
            Align2::LEFT_CENTER,
            "FCC Filler",
            font(18.0),
            t.fg,
        );
        ui.painter().text(
            Pos2::new(row.left() + 46.0, row.center().y + 11.0),
            Align2::LEFT_CENTER,
            format!("v{}", config::VERSION),
            font(11.5),
            t.dim,
        );

        // Stepper in the middle.
        self.stepper(ui, t, snap, row);

        // Right side: counter, theme, agent.
        let right = Rect::from_min_max(
            Pos2::new(row.right() - 480.0, row.top()),
            Pos2::new(row.right(), row.bottom()),
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(right)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                if chip(ui, t, if snap.dark { "Light" } else { "Dark" }, false).clicked() {
                    let dark = {
                        let mut state = self.shared.lock().unwrap();
                        state.dark = !state.dark;
                        config::save_dark(state.dark);
                        state.dark
                    };
                    self.dark = dark;
                    apply_style(ui.ctx(), &Theme::new(dark));
                }
                let online = snap.agent.online();
                agent_dot(ui, t, online);
                let (state, text) = self.counter(snap);
                counter_pill(ui, t, state, &text);
            },
        );
        ui.add_space(6.0);
    }

    /// The count shown at the top, kept live.
    fn counter(&self, snap: &Snapshot) -> (StepState, String) {
        match self.screen {
            Screen::Checks | Screen::Splash => {
                let total = snap.checks.len().max(6);
                let done = snap.checks.iter().filter(|c| c.state.finished()).count();
                let state = if snap.checks.iter().any(|c| c.state == StepState::Failed) {
                    StepState::Failed
                } else if done == total {
                    StepState::Done
                } else {
                    StepState::Active
                };
                (state, format!("{done} / {total} checks"))
            }
            Screen::Browser => {
                let ok = !snap.checks.iter().any(|c| c.state == StepState::Failed);
                (
                    if ok { StepState::Done } else { StepState::Warn },
                    "Ready to launch".to_string(),
                )
            }
            Screen::Run => match &snap.live {
                Some(s) if s.total > 0 => {
                    let state = if s.passed >= s.total {
                        StepState::Done
                    } else if snap.run.running {
                        StepState::Active
                    } else {
                        StepState::Pending
                    };
                    (state, format!("{} / {} steps", s.passed, s.total))
                }
                _ => {
                    let total = snap.pipeline.len();
                    let done = snap.pipeline.iter().filter(|p| p.state.finished()).count();
                    (
                        if total > 0 && done == total {
                            StepState::Done
                        } else {
                            StepState::Active
                        },
                        format!("{done} / {} setup steps", total.max(1)),
                    )
                }
            },
        }
    }

    fn stepper(&self, ui: &mut Ui, t: &Theme, snap: &Snapshot, row: Rect) {
        let stage = self.stage();
        let finished = snap
            .live
            .as_ref()
            .map(|s| s.total > 0 && s.passed >= s.total)
            .unwrap_or(false);
        let names = ["Dependencies", "Browser", "Progress"];
        let f = font(13.5);
        let gap = 44.0;
        let widths: Vec<f32> = names
            .iter()
            .map(|n| {
                ui.painter()
                    .layout_no_wrap(n.to_string(), f.clone(), t.fg)
                    .size()
                    .x
            })
            .collect();
        let total: f32 = widths.iter().map(|w| w + 34.0).sum::<f32>() + gap * 2.0;
        let mut x = row.center().x - total / 2.0;
        let cy = row.center().y;
        for (i, name) in names.iter().enumerate() {
            let center = Pos2::new(x + 12.0, cy);
            let done = i < stage || (i == 2 && finished);
            let current = i == stage && !done;
            if done {
                paint_status(ui, t, Id::unique(("stage", i)), center, 24.0, StepState::Done);
            } else if current && i == 2 && snap.run.running {
                paint_status(ui, t, Id::unique(("stage", i)), center, 24.0, StepState::Active);
            } else {
                let painter = ui.painter();
                if current {
                    painter.circle_filled(center, 15.0, t.glow(26));
                    painter.circle_stroke(center, 11.0, Stroke::new(1.8, t.accent));
                } else {
                    painter.circle_stroke(center, 11.0, Stroke::new(1.4, t.faint));
                }
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    font(12.5),
                    if current { t.accent } else { t.dim },
                );
            }
            ui.painter().text(
                Pos2::new(x + 32.0, cy),
                Align2::LEFT_CENTER,
                name,
                f.clone(),
                if current || done { t.fg } else { t.dim },
            );
            x += widths[i] + 34.0;
            if i + 1 < names.len() {
                ui.painter().line_segment(
                    [Pos2::new(x + 8.0, cy), Pos2::new(x + gap - 8.0, cy)],
                    Stroke::new(2.0, if done { t.accent } else { t.track }),
                );
                x += gap;
            }
        }
    }
}

fn counter_pill(ui: &mut Ui, t: &Theme, state: StepState, text: &str) {
    let f = font(14.5);
    let width = ui
        .painter()
        .layout_no_wrap(text.to_string(), f.clone(), t.fg)
        .size()
        .x;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width + 58.0, 38.0), Sense::hover());
    let radius = CornerRadius::same(255);
    let tint = match state {
        StepState::Failed => t.err,
        StepState::Warn => t.warn,
        _ => t.accent,
    };
    ui.painter().rect_filled(rect, radius, with_alpha(tint, 22));
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1.2, with_alpha(tint, 150)),
        egui::StrokeKind::Inside,
    );
    paint_status(
        ui,
        t,
        Id::unique("counter-icon"),
        Pos2::new(rect.left() + 20.0, rect.center().y),
        20.0,
        state,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        f,
        t.fg,
    );
}

fn agent_dot(ui: &mut Ui, t: &Theme, online: bool) {
    let label = if online { "Agent connected" } else { "Agent offline" };
    let f = font(12.5);
    let width = ui
        .painter()
        .layout_no_wrap(label.to_string(), f.clone(), t.dim)
        .size()
        .x;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width + 22.0, 30.0), Sense::hover());
    let color = if online { t.accent } else { t.faint };
    let c = Pos2::new(rect.left() + 6.0, rect.center().y);
    if online {
        ui.painter().circle_filled(c, 7.0, t.glow(40));
    }
    ui.painter().circle_filled(c, 3.5, color);
    ui.painter().text(
        Pos2::new(rect.left() + 18.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        f,
        t.dim,
    );
}

// ================================================================ checks

impl App {
    fn screen_checks(&mut self, ui: &mut Ui, t: &Theme, snap: &Snapshot, now: f64) {
        if !self.checks_started {
            self.checks_started = true;
            setup::spawn_checks(self.shared.clone());
        }
        let checks = &snap.checks;
        let total = checks.len().max(1);
        let done = checks.iter().filter(|c| c.state.finished()).count();
        let all_done = !checks.is_empty() && done == checks.len() && !snap.checks_running;
        let any_failed = checks.iter().any(|c| c.state == StepState::Failed);
        let all_clean = all_done && checks.iter().all(|c| c.state == StepState::Done);

        if all_clean {
            let at = *self.auto_advance_at.get_or_insert(now + 1.2);
            if now >= at {
                self.screen = Screen::Browser;
                return;
            }
        } else {
            self.auto_advance_at = None;
        }

        column(ui, 740.0, |ui| {
            ui.add_space(18.0);
            ui.label(RichText::new("Checking your setup").size(30.0).color(t.fg));
            ui.add_space(2.0);
            ui.label(
                RichText::new("Making sure everything fcc-filler needs is in place.")
                    .size(14.5)
                    .color(t.dim),
            );
            ui.add_space(18.0);

            card(ui, t, 22, |ui| {
                ui.horizontal(|ui| {
                    caption(ui, t, "System checks");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{done} / {total}"))
                                .size(13.0)
                                .color(t.dim),
                        );
                    });
                });
                ui.add_space(8.0);
                glow_bar(
                    ui,
                    t,
                    "checks-bar",
                    done as f32 / total as f32,
                    Vec2::new(ui.available_width(), 8.0),
                );
                ui.add_space(10.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, check) in checks.iter().enumerate() {
                    check_row(ui, t, check, i + 1 < checks.len());
                }
                if checks.is_empty() {
                    ui.label(RichText::new("starting...").color(t.dim));
                }
            });

            ui.add_space(18.0);
            let browser_use_fixable = checks
                .iter()
                .any(|c| c.id == "browser-use" && c.fixable && c.state == StepState::Failed);
            ui.horizontal(|ui| {
                if pill_button(ui, t, "Check again", Btn::Ghost, !snap.checks_running).clicked() {
                    self.auto_advance_at = None;
                    setup::spawn_checks(self.shared.clone());
                }
                if browser_use_fixable
                    && pill_button(ui, t, "Install browser-use", Btn::Secondary, !snap.checks_running)
                        .clicked()
                {
                    self.shared.lock().unwrap().checks_running = true;
                    setup::install_browser_use(self.shared.clone());
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let ready = all_done && !any_failed;
                    if pill_button(ui, t, "Continue", Btn::Primary, ready).clicked() {
                        self.screen = Screen::Browser;
                    }
                    if all_clean {
                        ui.label(
                            RichText::new("All good, continuing...")
                                .size(13.0)
                                .color(t.accent),
                        );
                    } else if all_done && any_failed {
                        ui.label(
                            RichText::new("Fix the red items to continue")
                                .size(13.0)
                                .color(t.err),
                        );
                    } else if all_done {
                        ui.label(
                            RichText::new("Some items need a look, you can still continue")
                                .size(13.0)
                                .color(t.warn),
                        );
                    }
                });
            });
        });
    }
}

fn check_row(ui: &mut Ui, t: &Theme, check: &Check, separator: bool) {
    let show_hint = matches!(check.state, StepState::Failed | StepState::Warn)
        && !check.hint.is_empty();
    let height = if show_hint { 66.0 } else { 54.0 };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let cy = rect.top() + if show_hint { 22.0 } else { height / 2.0 - 9.0 };
    paint_status(
        ui,
        t,
        Id::unique(("check", check.id)),
        Pos2::new(rect.left() + 14.0, rect.center().y),
        24.0,
        check.state,
    );
    let painter = ui.painter();
    let max_w = rect.width() - 56.0;
    painter.text(
        Pos2::new(rect.left() + 44.0, cy),
        Align2::LEFT_CENTER,
        &check.label,
        font(15.5),
        if check.state == StepState::Pending { t.dim } else { t.fg },
    );
    let detail_color = match check.state {
        StepState::Failed => t.err,
        StepState::Warn => t.warn,
        _ => t.dim,
    };
    let f = font(12.5);
    painter.text(
        Pos2::new(rect.left() + 44.0, cy + 19.0),
        Align2::LEFT_CENTER,
        fit_text(painter, &check.detail, &f, max_w),
        f.clone(),
        detail_color,
    );
    if show_hint {
        painter.text(
            Pos2::new(rect.left() + 44.0, cy + 36.0),
            Align2::LEFT_CENTER,
            fit_text(painter, &check.hint, &f, max_w),
            f,
            t.dim,
        );
    }
    if separator {
        painter.line_segment(
            [
                Pos2::new(rect.left() + 44.0, rect.bottom()),
                Pos2::new(rect.right(), rect.bottom()),
            ],
            Stroke::new(1.0, t.border),
        );
    }
}

// ================================================================ browser

impl App {
    fn ensure_default_browser(&mut self, snap: &Snapshot) {
        if self.browser_default_set {
            return;
        }
        self.browser_default_set = true;
        let list = &snap.browsers;
        let from_options = snap.opts.browser.clone().filter(|p| p.is_file());
        let saved = config::load_browser_choice()
            .filter(|p| list.iter().any(|b| &b.path == p));
        let pick = from_options
            .or(saved)
            .or_else(|| list.iter().find(|b| b.helium).map(|b| b.path.clone()))
            .or_else(|| list.first().map(|b| b.path.clone()));
        if let Some(path) = pick {
            self.shared.lock().unwrap().options.browser = Some(path);
        }
    }

    fn screen_browser(&mut self, ui: &mut Ui, t: &Theme, snap: &Snapshot) {
        self.ensure_default_browser(snap);
        let selected = snap.opts.browser.clone();
        let selected_name = selected
            .as_ref()
            .map(|p| config::browser_label(p))
            .unwrap_or_else(|| "browser".to_string());
        let running = snap.run.running;

        column(ui, 740.0, |ui| {
            ui.add_space(14.0);
            ui.label(RichText::new("Pick a browser").size(30.0).color(t.fg));
            ui.add_space(2.0);
            ui.label(
                RichText::new(format!(
                    "It opens with remote debugging on port {} and goes straight to freeCodeCamp. It uses its own profile, so your normal browser stays untouched.",
                    snap.opts.cdp_port
                ))
                .size(14.0)
                .color(t.dim),
            );
            ui.add_space(14.0);

            card(ui, t, 18, |ui| {
                ui.horizontal(|ui| {
                    caption(ui, t, "Chromium browsers found");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(snap.browsers.len().to_string())
                                .size(13.0)
                                .color(t.dim),
                        );
                    });
                });
                ui.add_space(6.0);
                ui.spacing_mut().item_spacing.y = 4.0;
                if snap.browsers.is_empty() {
                    ui.label(
                        RichText::new("No Chromium browser found. Install Helium, Chrome, Edge or Brave, or add the path below.")
                            .size(13.5)
                            .color(t.warn),
                    );
                }
                for b in &snap.browsers {
                    let is_selected = selected.as_ref() == Some(&b.path);
                    if browser_row(ui, t, b, is_selected).clicked() {
                        self.shared.lock().unwrap().options.browser = Some(b.path.clone());
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut self.manual_path)
                            .hint_text("Other browser: paste the full path to its executable")
                            .desired_width(ui.available_width() - 150.0)
                            .margin(Margin::symmetric(12, 9)),
                    );
                    let path = std::path::PathBuf::from(self.manual_path.trim());
                    let valid = path.is_file();
                    if pill_button(ui, t, "Add browser", Btn::Ghost, valid).clicked() {
                        let mut state = self.shared.lock().unwrap();
                        if !state.browsers.iter().any(|b| b.path == path) {
                            state.browsers.push(BrowserInfo {
                                name: config::browser_label(&path),
                                helium: false,
                                path: path.clone(),
                            });
                        }
                        state.options.browser = Some(path);
                        self.manual_path.clear();
                    }
                });
            });

            ui.add_space(12.0);
            card(ui, t, 18, |ui| {
                caption(ui, t, "Run options");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Course").size(13.5).color(t.dim));
                    let mut superblock = snap.opts.superblock.clone();
                    let response = ui.add_enabled(
                        !running,
                        TextEdit::singleline(&mut superblock)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(ui.available_width())
                            .margin(Margin::symmetric(12, 9)),
                    );
                    if response.changed() {
                        self.shared.lock().unwrap().options.superblock = superblock;
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Mode").size(13.5).color(t.dim));
                    for mode in ["all", "quizzes", "workshops", "labs"] {
                        if chip(ui, t, mode, snap.opts.mode == mode).clicked() {
                            self.shared.lock().unwrap().options.mode = mode.to_string();
                        }
                    }
                    ui.add_space(8.0);
                    if chip(ui, t, "resume where it stopped", snap.opts.resume).clicked() {
                        let mut state = self.shared.lock().unwrap();
                        state.options.resume = !state.options.resume;
                    }
                });
            });

            if !snap.pipeline.is_empty() {
                ui.add_space(12.0);
                self.setup_strip(ui, t, snap);
            }

            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if pill_button(ui, t, "Back", Btn::Ghost, true).clicked() {
                    self.screen = Screen::Checks;
                }
                if pill_button(ui, t, "Only open browser", Btn::Secondary, selected.is_some())
                    .clicked()
                {
                    if let Some(path) = &selected {
                        config::save_browser_choice(path);
                    }
                    let shared = self.shared.clone();
                    std::thread::spawn(move || {
                        let result = automation::open_browser(&shared);
                        let mut state = shared.lock().unwrap();
                        match result {
                            Ok(message) => state.set_toast(message),
                            Err(error) => state.set_toast(format!("browser error: {error}")),
                        }
                        state.wake();
                    });
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = format!("Open {selected_name} and start");
                    if pill_button(ui, t, &label, Btn::Primary, selected.is_some() && !running)
                        .clicked()
                    {
                        if let Some(path) = &selected {
                            config::save_browser_choice(path);
                        }
                        let result = automation::start(self.shared.clone());
                        let ok = result.is_ok();
                        self.act(result);
                        if ok {
                            self.screen = Screen::Run;
                        }
                    }
                });
            });
        });
    }
}

fn browser_row(ui: &mut Ui, t: &Theme, b: &BrowserInfo, selected: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 64.0), Sense::click());
    let hot = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hot"), response.hovered(), 0.14);
    let on = ui
        .ctx()
        .animate_bool_with_time(response.id.with("on"), selected, 0.18);
    let radius = CornerRadius::same(16);
    let painter = ui.painter();
    painter.rect_filled(rect, radius, with_alpha(t.fg, (hot * 10.0) as u8));
    painter.rect_filled(rect, radius, with_alpha(t.accent, (on * 26.0) as u8));
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(
            if selected { 1.6 } else { 1.0 },
            if selected { t.accent } else { t.border },
        ),
        egui::StrokeKind::Inside,
    );
    // Radio.
    let rc = Pos2::new(rect.left() + 24.0, rect.center().y);
    painter.circle_stroke(rc, 9.0, Stroke::new(1.6, if selected { t.accent } else { t.faint }));
    if on > 0.01 {
        painter.circle_filled(rc, 5.0 * on, t.accent);
    }
    // Avatar.
    let ac = Pos2::new(rect.left() + 66.0, rect.center().y);
    painter.circle_filled(ac, 19.0, with_alpha(t.accent, if b.helium { 46 } else { 24 }));
    painter.text(
        ac,
        Align2::CENTER_CENTER,
        b.name.chars().next().unwrap_or('?').to_string(),
        font(18.0),
        t.accent,
    );
    painter.text(
        Pos2::new(rect.left() + 98.0, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        &b.name,
        font(15.5),
        t.fg,
    );
    let f = font(12.0);
    let path = b.path.display().to_string();
    let max_w = rect.width() - 98.0 - if b.helium { 150.0 } else { 20.0 };
    painter.text(
        Pos2::new(rect.left() + 98.0, rect.center().y + 12.0),
        Align2::LEFT_CENTER,
        fit_text(painter, &path, &f, max_w),
        f,
        t.dim,
    );
    if b.helium {
        let badge_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 74.0, rect.center().y),
            Vec2::new(116.0, 24.0),
        );
        painter.rect_filled(badge_rect, CornerRadius::same(255), t.glow(30));
        painter.rect_stroke(
            badge_rect,
            CornerRadius::same(255),
            Stroke::new(1.0, t.glow(130)),
            egui::StrokeKind::Inside,
        );
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            "RECOMMENDED",
            font(11.0),
            t.accent,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ================================================================ run

impl App {
    fn screen_run(&mut self, ui: &mut Ui, t: &Theme, snap: &Snapshot) {
        let s = snap.live.clone().unwrap_or_default();
        let finished = s.total > 0 && s.passed >= s.total;

        if s.current.block != self.last_block && !s.current.block.is_empty() {
            self.last_block = s.current.block.clone();
            self.scroll_to_current = true;
        }

        ui.add_space(6.0);
        self.hero(ui, t, snap, &s, finished);

        if !snap.pipeline.is_empty() {
            ui.add_space(12.0);
            self.setup_strip(ui, t, snap);
        }
        ui.add_space(12.0);

        let drawer = if self.details_open { 220.0 } else { 0.0 };
        let body_h = (ui.available_height() - 52.0 - drawer).max(170.0);
        let width = ui.available_width();
        let gap = 14.0;
        let left_w = ((width - gap) * 0.58).floor();
        let right_w = width - gap - left_w;

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            fixed(ui, left_w, body_h, |ui| {
                self.blocks_card(ui, t, &s, body_h);
            });
            fixed(ui, right_w, body_h, |ui| {
                self.now_card(ui, t, snap, &s, finished);
                ui.add_space(12.0);
                let used = ui.min_rect().height();
                feed_card(ui, t, &s, (body_h - used).max(120.0));
            });
        });

        ui.add_space(10.0);
        if self.details_open {
            self.details(ui, t, snap, &s, drawer - 10.0);
        }
        self.bottom_bar(ui, t, snap);
    }

    fn hero(&mut self, ui: &mut Ui, t: &Theme, snap: &Snapshot, s: &Status, finished: bool) {
        let ratio = state::pct(s.passed, s.total);
        let running = snap.run.running;
        card(ui, t, 20, |ui| {
            let full = ui.available_width();
            let ring = 124.0;
            let right_w = 190.0;
            let mid_w = full - ring - right_w - 40.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                progress_ring(ui, t, "hero-ring", ratio, ring);
                ui.allocate_ui(Vec2::new(mid_w, ring), |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        caption(ui, t, "Total progress");
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(RichText::new(s.passed.to_string()).size(44.0).color(t.fg));
                            ui.label(
                                RichText::new(if s.total > 0 {
                                    format!("/ {} steps", s.total)
                                } else {
                                    "steps".to_string()
                                })
                                .size(18.0)
                                .color(t.dim),
                            );
                        });
                        glow_bar(ui, t, "hero-bar", ratio, Vec2::new(mid_w, 10.0));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            for (label, key) in
                                [("MCQs", "mcq"), ("Workshops", "workshop"), ("Labs", "lab")]
                            {
                                let done = s.done.get(key).copied().unwrap_or(0);
                                let total = s.totals.get(key).copied().unwrap_or(0);
                                kind_pill(ui, t, label, done, total, running);
                            }
                        });
                    });
                });
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, ring),
                    Layout::top_down(Align::Max),
                    |ui| {
                        let (text, color, filled) = if running {
                            ("RUNNING", t.accent, true)
                        } else if finished {
                            ("COMPLETE", t.accent, true)
                        } else if s.total > 0 {
                            ("STOPPED", t.warn, false)
                        } else {
                            ("IDLE", t.dim, false)
                        };
                        badge(ui, t, text, color, filled);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(timing_text(s, running))
                                .size(12.5)
                                .color(t.dim),
                        );
                        ui.add_space(8.0);
                        if running {
                            if pill_button(ui, t, "Stop", Btn::Danger, true).clicked() {
                                let result = automation::stop(&self.shared);
                                self.act(result);
                            }
                        } else if pill_button(ui, t, "Run again", Btn::Primary, true).clicked() {
                            let result = automation::start(self.shared.clone());
                            self.act(result);
                        }
                    },
                );
            });
        });
    }

    fn setup_strip(&mut self, ui: &mut Ui, t: &Theme, snap: &Snapshot) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            for step in &snap.pipeline {
                step_chip(ui, t, step);
            }
        });
        if let Some(failed) = snap.pipeline.iter().find(|p| p.state == StepState::Failed) {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("{}: {}", failed.label, failed.detail))
                        .size(13.0)
                        .color(t.err),
                );
            });
            ui.add_space(6.0);
            let has_engine = snap.pipeline.iter().any(|p| p.id == "engine");
            ui.horizontal(|ui| {
                if pill_button(ui, t, "Retry", Btn::Secondary, !snap.run.running).clicked() {
                    if has_engine {
                        let result = automation::start(self.shared.clone());
                        self.act(result);
                    } else {
                        let shared = self.shared.clone();
                        std::thread::spawn(move || {
                            let _ = automation::open_browser(&shared);
                        });
                    }
                }
                if self.screen == Screen::Run
                    && pill_button(ui, t, "Back to setup", Btn::Ghost, !snap.run.running).clicked()
                {
                    self.screen = Screen::Browser;
                }
            });
        }
    }

    fn blocks_card(&mut self, ui: &mut Ui, t: &Theme, s: &Status, height: f32) {
        card(ui, t, 18, |ui| {
            ui.set_min_height(height - 36.0);
            let done_blocks = s.blocks.iter().filter(|b| b.total > 0 && b.done >= b.total).count();
            ui.horizontal(|ui| {
                caption(ui, t, "Course progress");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !s.blocks.is_empty() {
                        ui.label(
                            RichText::new(format!("{done_blocks} of {} blocks", s.blocks.len()))
                                .size(12.5)
                                .color(t.dim),
                        );
                    }
                });
            });
            ui.add_space(6.0);
            if s.blocks.is_empty() {
                waiting_line(ui, t, "Waiting for the engine to read the course...");
                return;
            }
            let scroll = self.scroll_to_current;
            let mut consumed = false;
            ScrollArea::vertical()
                .id_salt("blocks")
                .max_height(height - 36.0 - 44.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let count = s.blocks.len();
                    for (i, block) in s.blocks.iter().enumerate() {
                        let current = !s.current.block.is_empty() && s.current.block == block.name;
                        let response = block_row(ui, t, block, current, i + 1 == count);
                        if current && scroll {
                            response.scroll_to_me(Some(Align::Center));
                            consumed = true;
                        }
                    }
                });
            if consumed {
                self.scroll_to_current = false;
            }
        });
    }

    fn now_card(&self, ui: &mut Ui, t: &Theme, snap: &Snapshot, s: &Status, finished: bool) {
        card(ui, t, 18, |ui| {
            caption(ui, t, "Now");
            ui.add_space(8.0);
            if finished {
                ui.horizontal(|ui| {
                    status_icon(ui, t, "now-icon", StepState::Done, 28.0);
                    ui.label(RichText::new("All steps complete").size(17.0).color(t.fg));
                });
            } else if s.current.slug.is_empty() {
                let text = if snap.run.running {
                    "Waiting for the engine..."
                } else {
                    "Nothing running"
                };
                waiting_line(ui, t, text);
            } else {
                ui.horizontal(|ui| {
                    status_icon(ui, t, "now-icon", StepState::Active, 26.0);
                    let f = font(17.0);
                    let name = fit_text(ui.painter(), &s.current.slug, &f, ui.available_width());
                    ui.label(RichText::new(name).size(17.0).color(t.fg));
                });
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!(
                        "{}  ·  {}",
                        if s.current.kind.is_empty() { "step" } else { &s.current.kind },
                        if s.current.block.is_empty() { "-" } else { &s.current.block },
                    ))
                    .size(12.5)
                    .color(t.dim),
                );
                if s.ai.waiting > 0 {
                    ui.add_space(8.0);
                    badge(ui, t, "Waiting for AI code", t.warn, false);
                }
            }
        });
    }

    fn bottom_bar(&mut self, ui: &mut Ui, t: &Theme, snap: &Snapshot) {
        ui.horizontal(|ui| {
            let label = if self.details_open { "Hide details" } else { "Details" };
            if chip(ui, t, label, self.details_open).clicked() {
                self.details_open = !self.details_open;
            }
            ui.label(
                RichText::new(format!("{}  ·  mode {}", snap.opts.superblock, snap.opts.mode))
                    .size(12.5)
                    .color(t.dim),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if chip(ui, t, "Copy MCP config", false).clicked() {
                    let config = format!(
                        "{{\"mcpServers\":{{\"fcc-filler\":{{\"type\":\"http\",\"url\":\"http://127.0.0.1:{}/mcp\"}}}}}}",
                        snap.opts.mcp_port
                    );
                    ui.ctx().copy_text(config);
                    self.shared
                        .lock()
                        .unwrap()
                        .set_toast("MCP config copied to the clipboard");
                }
            });
        });
    }

    fn details(&mut self, ui: &mut Ui, t: &Theme, snap: &Snapshot, s: &Status, height: f32) {
        card(ui, t, 16, |ui| {
            ui.set_min_height(height - 32.0);
            ui.horizontal(|ui| {
                for (tab, name) in [
                    (Tab::Events, "Events"),
                    (Tab::Repair, "Checks and self-repair"),
                    (Tab::Agent, "AI agent"),
                    (Tab::Output, "Process output"),
                ] {
                    if chip(ui, t, name, self.tab == tab).clicked() {
                        self.tab = tab;
                    }
                }
            });
            ui.add_space(6.0);
            ScrollArea::vertical()
                .id_salt("details")
                .max_height(height - 32.0 - 48.0)
                .auto_shrink([false, false])
                .show(ui, |ui| match self.tab {
                    Tab::Events => {
                        if s.events.is_empty() {
                            ui.label(RichText::new("no events yet").color(t.dim));
                        }
                        for event in s.events.iter().rev().take(80) {
                            let level = event.level.to_ascii_lowercase();
                            let color = match level.as_str() {
                                "err" => t.err,
                                "fix" => t.warn,
                                "ok" => t.accent,
                                _ => t.dim,
                            };
                            ui.horizontal_top(|ui| {
                                ui.label(
                                    RichText::new(state::hhmmss(event.t))
                                        .font(mono(11.5))
                                        .color(t.faint),
                                );
                                badge(ui, t, &level, color, false);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&event.text).size(12.5).color(t.fg),
                                    )
                                    .wrap(),
                                );
                            });
                        }
                    }
                    Tab::Repair => {
                        if s.checkpoints.is_empty() {
                            ui.label(RichText::new("no checkpoint yet").color(t.dim));
                        }
                        for checkpoint in s.checkpoints.iter().rev() {
                            ui.horizontal_top(|ui| {
                                ui.label(
                                    RichText::new(state::hhmmss(checkpoint.t))
                                        .font(mono(11.5))
                                        .color(t.faint),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&checkpoint.text).size(12.5).color(t.fg),
                                    )
                                    .wrap(),
                                );
                            });
                        }
                        if s.site.total > 0 {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!(
                                    "site says {} of {} steps complete  ·  certification: {}",
                                    s.site.passed,
                                    s.site.total,
                                    if s.site.cert.is_empty() { "button not shown" } else { &s.site.cert }
                                ))
                                .size(12.5)
                                .color(t.dim),
                            );
                        }
                    }
                    Tab::Agent => {
                        let lines = [
                            format!(
                                "MCP endpoint   http://127.0.0.1:{}/mcp",
                                snap.opts.mcp_port
                            ),
                            format!(
                                "client         {}",
                                if snap.agent.client.is_empty() {
                                    "waiting for a client".to_string()
                                } else {
                                    format!("{} {}", snap.agent.client, snap.agent.version)
                                }
                            ),
                            format!(
                                "requests       {}   tools {}   last {}",
                                snap.agent.requests,
                                snap.agent.tool_calls,
                                if snap.agent.last_tool.is_empty() { "-" } else { &snap.agent.last_tool }
                            ),
                            format!(
                                "ai backend     {}   calls {}   waiting {}",
                                if s.ai.backend.is_empty() { "off" } else { &s.ai.backend },
                                s.ai.calls,
                                s.ai.waiting
                            ),
                            format!("task inbox     {} pending", count_tasks(&snap.opts)),
                        ];
                        for line in lines {
                            ui.label(RichText::new(line).font(mono(12.5)).color(t.fg));
                        }
                    }
                    Tab::Output => {
                        if let Some(error) = &snap.run.last_error {
                            ui.label(RichText::new(error).size(12.5).color(t.err));
                            ui.add_space(4.0);
                        }
                        if snap.run.log.is_empty() {
                            ui.label(RichText::new("no output yet").color(t.dim));
                        }
                        for line in snap.run.log.iter().rev().take(60) {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(line).font(mono(11.5)).color(t.dim),
                                )
                                .wrap(),
                            );
                        }
                    }
                });
        });
    }

    fn act(&self, result: Result<String, String>) {
        let mut state = self.shared.lock().unwrap();
        match result {
            Ok(message) => state.set_toast(message),
            Err(error) => state.set_toast(format!("error: {error}")),
        }
        state.wake();
    }

    fn toast(&self, ctx: &egui::Context, t: &Theme, snap: &Snapshot) {
        let Some((message, at)) = &snap.toast else {
            return;
        };
        if at.elapsed() > Duration::from_secs(6) || self.screen == Screen::Splash {
            return;
        }
        egui::Area::new(Id::unique("toast"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, -22.0])
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(if t.dark { Color32::from_rgb(28, 33, 30) } else { t.raised })
                    .stroke(Stroke::new(1.0, t.glow(140)))
                    .corner_radius(CornerRadius::same(255))
                    .inner_margin(Margin::symmetric(20, 10))
                    .show(ui, |ui| {
                        ui.label(RichText::new(message).size(13.5).color(t.fg));
                    });
            });
    }
}

// ================================================================ widgets

/// A top-down block of exactly `w` pixels, placed at the cursor (safe inside a horizontal row).
fn fixed<R>(ui: &mut Ui, w: f32, h: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let rect = Rect::from_min_size(ui.cursor().min, Vec2::new(w, h));
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.set_width(w);
            add(ui)
        },
    )
    .inner
}

/// Centre a column of at most `max` pixels.
fn column(ui: &mut Ui, max: f32, add: impl FnOnce(&mut Ui)) {
    let avail = ui.available_width();
    let width = avail.min(max);
    ui.horizontal_top(|ui| {
        ui.add_space(((avail - width) / 2.0).max(0.0));
        ui.vertical(|ui| {
            ui.set_width(width);
            add(ui);
        });
    });
}

fn waiting_line(ui: &mut Ui, t: &Theme, text: &str) {
    ui.horizontal(|ui| {
        status_icon(ui, t, ("wait", text), StepState::Active, 20.0);
        ui.label(RichText::new(text).size(14.0).color(t.dim));
    });
}

fn kind_pill(ui: &mut Ui, t: &Theme, label: &str, done: u64, total: u64, running: bool) {
    let text = format!("{label}  {done}/{total}");
    let f = font(12.5);
    let width = ui
        .painter()
        .layout_no_wrap(text.clone(), f.clone(), t.fg)
        .size()
        .x;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width + 44.0, 28.0), Sense::hover());
    let complete = total > 0 && done >= total;
    let radius = CornerRadius::same(255);
    ui.painter().rect_filled(
        rect,
        radius,
        if complete { t.glow(22) } else { with_alpha(t.fg, 8) },
    );
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, if complete { t.glow(130) } else { t.border }),
        egui::StrokeKind::Inside,
    );
    let state = if complete {
        StepState::Done
    } else if running && done > 0 {
        StepState::Pending
    } else {
        StepState::Pending
    };
    paint_status(
        ui,
        t,
        Id::unique(("kind", label)),
        Pos2::new(rect.left() + 16.0, rect.center().y),
        16.0,
        state,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 30.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        f,
        t.fg,
    );
}

fn step_chip(ui: &mut Ui, t: &Theme, step: &PipeStep) {
    let f = font(13.0);
    let width = ui
        .painter()
        .layout_no_wrap(step.label.clone(), f.clone(), t.fg)
        .size()
        .x;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width + 50.0, 36.0), Sense::hover());
    let tint = match step.state {
        StepState::Failed => t.err,
        StepState::Warn => t.warn,
        StepState::Pending => t.faint,
        _ => t.accent,
    };
    let radius = CornerRadius::same(255);
    ui.painter().rect_filled(
        rect,
        radius,
        with_alpha(tint, if step.state == StepState::Pending { 0 } else { 18 }),
    );
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(
            1.1,
            with_alpha(
                tint,
                if step.state == StepState::Pending { 255 } else { 120 },
            ),
        ),
        egui::StrokeKind::Inside,
    );
    paint_status(
        ui,
        t,
        Id::unique(("pipe", step.id)),
        Pos2::new(rect.left() + 20.0, rect.center().y),
        20.0,
        step.state,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        &step.label,
        f,
        if step.state == StepState::Pending { t.dim } else { t.fg },
    );
    if !step.detail.is_empty() {
        response.on_hover_text(&step.detail);
    }
}

fn block_row(ui: &mut Ui, t: &Theme, b: &Block, current: bool, last: bool) -> egui::Response {
    let w = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, 52.0), Sense::hover());
    let done = b.total > 0 && b.done >= b.total;
    let state = if done {
        StepState::Done
    } else if current {
        StepState::Active
    } else {
        StepState::Pending
    };
    let x = rect.left() + 16.0;
    let cy = rect.top() + 26.0;
    if current {
        let hi = rect.shrink2(Vec2::new(0.0, 3.0));
        ui.painter().rect_filled(hi, CornerRadius::same(14), t.glow(14));
        ui.painter().rect_stroke(
            hi,
            CornerRadius::same(14),
            Stroke::new(1.0, t.glow(70)),
            egui::StrokeKind::Inside,
        );
    }
    if !last {
        ui.painter().line_segment(
            [Pos2::new(x, cy + 13.0), Pos2::new(x, rect.bottom() + 13.0)],
            Stroke::new(2.0, if done { t.glow(120) } else { t.track }),
        );
    }
    paint_status(ui, t, Id::unique(("blk", &b.name)), Pos2::new(x, cy), 22.0, state);

    let painter = ui.painter();
    let right_w = 150.0;
    let f = font(14.5);
    let name = fit_text(painter, &b.name, &f, w - 44.0 - right_w - 8.0);
    painter.text(
        Pos2::new(rect.left() + 42.0, cy - 8.0),
        Align2::LEFT_CENTER,
        name,
        f,
        if current || done { t.fg } else { t.dim },
    );
    painter.text(
        Pos2::new(rect.left() + 42.0, cy + 11.0),
        Align2::LEFT_CENTER,
        &b.kind,
        font(11.5),
        t.faint,
    );
    // Mini bar and count.
    let ratio = state::pct(b.done, b.total);
    let bar = Rect::from_min_size(
        Pos2::new(rect.right() - 138.0, cy - 3.0),
        Vec2::new(80.0, 6.0),
    );
    painter.rect_filled(bar, CornerRadius::same(3), t.track);
    if ratio > 0.0 {
        painter.rect_filled(
            Rect::from_min_size(bar.min, Vec2::new((bar.width() * ratio).max(6.0), 6.0)),
            CornerRadius::same(3),
            t.accent,
        );
    }
    painter.text(
        Pos2::new(rect.right() - 10.0, cy),
        Align2::RIGHT_CENTER,
        format!("{}/{}", b.done, b.total),
        font(12.5),
        if done { t.accent } else { t.dim },
    );
    response
}

fn feed_card(ui: &mut Ui, t: &Theme, s: &Status, height: f32) {
    card(ui, t, 18, |ui| {
        ui.set_min_height(height - 36.0);
        ui.horizontal(|ui| {
            caption(ui, t, "Completed steps");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} done", s.passed))
                        .size(12.5)
                        .color(t.dim),
                );
            });
        });
        ui.add_space(6.0);
        if s.recent.is_empty() {
            ui.label(RichText::new("Finished steps appear here.").size(13.5).color(t.dim));
            return;
        }
        ScrollArea::vertical()
            .id_salt("feed")
            .max_height((height - 36.0 - 44.0).max(60.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for item in s.recent.iter().rev().take(40) {
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
                    let state = match item.status.as_str() {
                        "PASS" => StepState::Done,
                        "FAIL" | "ERROR" => StepState::Failed,
                        _ => StepState::Warn,
                    };
                    paint_status(
                        ui,
                        t,
                        Id::unique(("feed", item.index, item.t.to_bits())),
                        Pos2::new(rect.left() + 11.0, rect.center().y),
                        18.0,
                        state,
                    );
                    let painter = ui.painter();
                    let f = font(13.5);
                    let name = fit_text(painter, &item.slug, &f, rect.width() - 28.0 - 96.0);
                    painter.text(
                        Pos2::new(rect.left() + 30.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        name,
                        f,
                        if state == StepState::Done { t.fg } else { t.warn },
                    );
                    painter.text(
                        Pos2::new(rect.right() - 2.0, rect.center().y),
                        Align2::RIGHT_CENTER,
                        state::hhmmss(item.t),
                        font(11.5),
                        t.faint,
                    );
                }
            });
    });
}

fn timing_text(s: &Status, running: bool) -> String {
    if s.started <= 0.0 {
        return "00:00:00".to_string();
    }
    let end = if running || s.updated <= 0.0 {
        state::epoch_now()
    } else {
        s.updated
    };
    let elapsed = end - s.started;
    let mut text = state::clock(elapsed);
    if running && s.passed >= 3 && s.total > s.passed {
        let rate = s.passed as f64 / elapsed.max(1.0);
        let left = (s.total - s.passed) as f64 / rate.max(1e-6);
        text.push_str(&format!("  ·  ~{} left", short_duration(left)));
    }
    text
}

pub fn short_duration(seconds: f64) -> String {
    let secs = seconds.max(0.0) as u64;
    if secs >= 3600 {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    } else if secs >= 60 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    }
}

fn count_tasks(opts: &config::Options) -> usize {
    let inbox = opts.ai_dir.join("inbox");
    std::fs::read_dir(inbox)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| {
                    entry.path().extension().and_then(|ext| ext.to_str()) == Some("json")
                })
                .count()
        })
        .unwrap_or(0)
}

// ================================================================ snapshot

struct Snapshot {
    /// Progress of a run from this session, or of a live external run. Never an old file.
    live: Option<Status>,
    agent: AgentState,
    run: RunState,
    #[allow(dead_code)]
    browser: BrowserState,
    opts: config::Options,
    toast: Option<(String, Instant)>,
    dark: bool,
    checks: Vec<Check>,
    checks_running: bool,
    browsers: Vec<BrowserInfo>,
    pipeline: Vec<PipeStep>,
    #[allow(dead_code)]
    status_mtime: Option<SystemTime>,
}

impl Snapshot {
    fn take(shared: &Shared) -> Self {
        let state = shared.lock().unwrap();
        let started = state.run.started_epoch;
        let live = state.status.clone().filter(|s| {
            if started > 0.0 {
                s.updated >= started - 1.0
            } else {
                state::epoch_now() - s.updated < 20.0
            }
        });
        Self {
            live,
            agent: state.agent.clone(),
            run: state.run.clone(),
            browser: state.browser.clone(),
            opts: state.options.clone(),
            toast: state.toast.clone(),
            dark: state.dark,
            checks: state.checks.clone(),
            checks_running: state.checks_running,
            browsers: state.browsers.clone(),
            pipeline: state.pipeline.clone(),
            status_mtime: state.status_mtime,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(short_duration(42.0), "42s");
        assert_eq!(short_duration(125.0), "2m 05s");
        assert_eq!(short_duration(3.0 * 3600.0 + 7.0 * 60.0), "3h 07m");
    }

    #[test]
    fn timing_shows_eta_after_three_steps() {
        let mut s = Status::default();
        s.started = state::epoch_now() - 600.0;
        s.passed = 10;
        s.total = 20;
        assert!(timing_text(&s, true).contains("left"));
        s.passed = 2;
        assert!(!timing_text(&s, true).contains("left"));
    }
}
