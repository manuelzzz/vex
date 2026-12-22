use crate::terminal_widget::{render_terminal, TerminalViewState};
use crate::theme;
use eframe::egui::{self, Frame, Key};
use std::collections::HashMap;
use std::time::Duration;
use uuid::Uuid;
use vex_core::pty::PtyManager;
use vex_core::state::{load_state, save_state, VexState};

#[allow(dead_code)]
pub struct AgentTab {
    pub session_id: String,
    pub title: String,
    pub cwd: String,
    pub shell_cmd: String,
}

pub struct VexApp {
    state: VexState,
    pty: PtyManager,
    tabs: Vec<AgentTab>,
    active_tab_id: Option<String>,
    view_states: HashMap<String, TerminalViewState>,
}

impl VexApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_vex_theme(&cc.egui_ctx);
        let state = load_state();
        let pty = PtyManager::new();

        let default_cwd = std::env::current_dir()
            .ok()
            .or_else(|| std::env::var_os("HOME").map(std::path::PathBuf::from))
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "/".to_string());

        let session_id = Uuid::new_v4().to_string();
        let _ = pty.spawn_session(session_id.clone(), &default_cwd, None, 24, 80);

        let mut view_states = HashMap::new();
        view_states.insert(session_id.clone(), TerminalViewState::default());

        let tabs = vec![AgentTab {
            session_id: session_id.clone(),
            title: "zsh".to_string(),
            cwd: default_cwd,
            shell_cmd: String::new(),
        }];

        Self {
            state,
            pty,
            tabs,
            active_tab_id: Some(session_id),
            view_states,
        }
    }

    fn handle_font_zoom(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            let cmd = i.modifiers.command;
            if !cmd || i.modifiers.alt {
                return;
            }
            if i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals) {
                self.state.terminal_font_size =
                    (self.state.terminal_font_size + 1.0).clamp(9.0, 22.0);
            } else if i.key_pressed(Key::Minus) {
                self.state.terminal_font_size =
                    (self.state.terminal_font_size - 1.0).clamp(9.0, 22.0);
            } else if i.key_pressed(Key::Num0) {
                self.state.terminal_font_size = 13.0;
            }
        });
    }
}

impl eframe::App for VexApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_font_zoom(ctx);

        let active_id = self
            .active_tab_id
            .clone()
            .or_else(|| self.tabs.first().map(|t| t.session_id.clone()));

        egui::CentralPanel::default()
            .frame(Frame::new().fill(theme::BG_TERMINAL).inner_margin(0.0))
            .show(ctx, |ui| {
                if let Some(ref sid) = active_id {
                    let view_state = self.view_states.entry(sid.clone()).or_default();
                    render_terminal(
                        ui,
                        &self.pty,
                        sid,
                        self.state.terminal_font_size,
                        view_state,
                        true,
                    );
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.label("No active agent session");
                    });
                }
            });

        let is_dirty = active_id
            .as_deref()
            .is_some_and(|sid| self.pty.is_dirty(sid));
        if is_dirty {
            if let Some(ref sid) = active_id {
                self.pty.clear_dirty(sid);
            }
            ctx.request_repaint_after(Duration::from_millis(16));
        } else {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.pty.kill_all();
        let _ = save_state(&self.state);
    }
}
