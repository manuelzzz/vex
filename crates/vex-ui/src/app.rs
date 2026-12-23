use crate::left_panel::{render_left_panel, LeftPanelAction, LeftPanelState};
use crate::preview::{is_markdown_path, PreviewMode};
use crate::right_panel::{render_right_panel, RightPanelAction, RightPanelState};
use crate::terminal_widget::{render_terminal, TerminalViewState};
use crate::theme;
use eframe::egui::{self, Frame, Key};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use uuid::Uuid;
use vex_core::fs::{get_repo_tree, read_file_content, FileTreeNode};
use vex_core::git::{
    get_git_branch, get_git_diff_stats, get_git_status, list_git_worktrees,
    merge_worktree_branch, remove_git_worktree, GitDiffStats, WorktreeInfo,
};
use vex_core::notify::send_native_notification;
use vex_core::pty::{AgentRuntimeStatus, PtyManager};
use vex_core::quota::{get_provider_real_usage, RealProviderWindow};
use vex_core::state::{load_state, save_scratchpad, save_state, VexState};

pub struct AgentTab {
    pub session_id: String,
    pub title: String,
    pub cwd: String,
    pub shell_cmd: String,
    pub provider: String,
}

struct RepoSnapshot {
    cwd: String,
    tree: Vec<FileTreeNode>,
    git_status: HashMap<String, String>,
    branch: String,
    diff_stats: GitDiffStats,
    worktrees: Vec<WorktreeInfo>,
}

pub struct VexApp {
    state: VexState,
    pty: PtyManager,
    tabs: Vec<AgentTab>,
    active_tab_id: Option<String>,
    view_states: HashMap<String, TerminalViewState>,
    left_panel: LeftPanelState,
    right_panel: RightPanelState,
    quota_rx: Option<mpsc::Receiver<Vec<RealProviderWindow>>>,
    last_quota_poll: Instant,
    repo_rx: Option<mpsc::Receiver<RepoSnapshot>>,
    last_repo_poll: Instant,
    last_synced_cwd: String,
    notified_waiting: HashSet<String>,
}

impl VexApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_vex_theme(&cc.egui_ctx);
        let state = load_state();
        let pty = PtyManager::new();

        let mut app = Self {
            state,
            pty,
            tabs: Vec::new(),
            active_tab_id: None,
            view_states: HashMap::new(),
            left_panel: LeftPanelState::default(),
            right_panel: RightPanelState::new(),
            quota_rx: None,
            last_quota_poll: Instant::now() - Duration::from_secs(30),
            repo_rx: None,
            last_repo_poll: Instant::now() - Duration::from_secs(30),
            last_synced_cwd: String::new(),
            notified_waiting: HashSet::new(),
        };

        let default_cwd = app.default_cwd();
        app.spawn_tab("zsh", "", "shell", Some(&default_cwd));
        app.trigger_quota_refresh();
        app.trigger_repo_refresh(&default_cwd);
        app
    }

    fn default_cwd(&self) -> String {
        if let Some(id) = &self.state.selected_repo_id {
            if let Some(repo) = self.state.repos.iter().find(|r| &r.id == id) {
                return repo.path.clone();
            }
        }
        std::env::current_dir()
            .ok()
            .or_else(|| std::env::var_os("HOME").map(std::path::PathBuf::from))
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "/".to_string())
    }

    fn active_cwd(&self) -> String {
        self.active_tab_id
            .as_deref()
            .and_then(|id| self.tabs.iter().find(|t| t.session_id == id))
            .map(|t| t.cwd.clone())
            .unwrap_or_else(|| self.default_cwd())
    }

    fn spawn_tab(&mut self, title: &str, cmd: &str, provider: &str, cwd: Option<&str>) {
        let resolved_cwd = cwd
            .map(ToString::to_string)
            .unwrap_or_else(|| self.default_cwd());
        let session_id = Uuid::new_v4().to_string();
        let shell_opt = if cmd.trim().is_empty() {
            None
        } else {
            Some(cmd.trim())
        };
        let _ = self
            .pty
            .spawn_session(session_id.clone(), &resolved_cwd, shell_opt, 24, 80);

        self.view_states
            .insert(session_id.clone(), TerminalViewState::default());
        self.tabs.push(AgentTab {
            session_id: session_id.clone(),
            title: title.to_string(),
            cwd: resolved_cwd,
            shell_cmd: cmd.trim().to_string(),
            provider: provider.to_string(),
        });
        self.active_tab_id = Some(session_id);
    }

    fn close_tab(&mut self, session_id: &str) {
        let _ = self.pty.kill(session_id);
        self.view_states.remove(session_id);
        self.notified_waiting.remove(session_id);

        if let Some(pos) = self.tabs.iter().position(|t| t.session_id == session_id) {
            self.tabs.remove(pos);
            if self.active_tab_id.as_deref() == Some(session_id) {
                let next_idx = pos.min(self.tabs.len().saturating_sub(1));
                self.active_tab_id = self.tabs.get(next_idx).map(|t| t.session_id.clone());
            }
        }
    }

    fn jump_next_blocked(&mut self) {
        if self.tabs.is_empty() {
            return;
        }
        let start = self
            .active_tab_id
            .as_deref()
            .and_then(|id| self.tabs.iter().position(|t| t.session_id == id))
            .map_or(0, |i| i + 1);

        for offset in 0..self.tabs.len() {
            let idx = (start + offset) % self.tabs.len();
            let sid = &self.tabs[idx].session_id;
            if self.pty.status(sid) == AgentRuntimeStatus::WaitingInput {
                self.active_tab_id = Some(sid.clone());
                return;
            }
        }
    }

    fn trigger_quota_refresh(&mut self) {
        self.last_quota_poll = Instant::now();
        let (tx, rx) = mpsc::channel();
        self.quota_rx = Some(rx);
        std::thread::spawn(move || {
            if let Ok(windows) = get_provider_real_usage() {
                let _ = tx.send(windows);
            }
        });
    }

    fn trigger_repo_refresh(&mut self, cwd: &str) {
        let cwd_owned = cwd.to_string();
        self.last_repo_poll = Instant::now();
        self.last_synced_cwd = cwd_owned.clone();
        let (tx, rx) = mpsc::channel();
        self.repo_rx = Some(rx);
        std::thread::spawn(move || {
            let tree = get_repo_tree(&cwd_owned).unwrap_or_default();
            let git_status = get_git_status(&cwd_owned).unwrap_or_default();
            let branch = get_git_branch(&cwd_owned).unwrap_or_else(|_| "unknown".to_string());
            let diff_stats = get_git_diff_stats(&cwd_owned);
            let worktrees = list_git_worktrees(&cwd_owned).unwrap_or_default();
            let _ = tx.send(RepoSnapshot {
                cwd: cwd_owned,
                tree,
                git_status,
                branch,
                diff_stats,
                worktrees,
            });
        });
    }

    fn poll_background_events(&mut self) {
        if let Some(rx) = &self.quota_rx {
            if let Ok(windows) = rx.try_recv() {
                for w in windows {
                    self.left_panel.quota_windows.insert(w.provider.clone(), w);
                }
                self.quota_rx = None;
            }
        }

        if self.last_quota_poll.elapsed() >= Duration::from_secs(15) && self.quota_rx.is_none() {
            self.trigger_quota_refresh();
        }

        if let Some(rx) = &self.repo_rx {
            if let Ok(snap) = rx.try_recv() {
                if snap.cwd == self.active_cwd() {
                    self.right_panel.repo_tree = snap.tree;
                    self.right_panel.git_status = snap.git_status;
                    self.right_panel.branch = snap.branch;
                    self.right_panel.diff_stats = snap.diff_stats;
                    self.right_panel.worktrees = snap.worktrees;
                }
                self.repo_rx = None;
            }
        }

        let current_cwd = self.active_cwd();
        if self.repo_rx.is_none()
            && (current_cwd != self.last_synced_cwd
                || (self.state.right_panel_open
                    && self.last_repo_poll.elapsed() >= Duration::from_secs(5)))
        {
            self.trigger_repo_refresh(&current_cwd);
        }

        let active_id = self.active_tab_id.clone();
        for tab in &self.tabs {
            let status = self.pty.status(&tab.session_id);
            if status == AgentRuntimeStatus::WaitingInput {
                if active_id.as_deref() != Some(tab.session_id.as_str())
                    && self.notified_waiting.insert(tab.session_id.clone())
                {
                    let _ = send_native_notification(
                        "VEX — Agent Waiting for Input",
                        &format!("{} ({}) needs your input.", tab.title, tab.provider),
                    );
                }
            } else {
                self.notified_waiting.remove(&tab.session_id);
            }

            if let Some(hit) = self.pty.take_quota_hit(&tab.session_id) {
                if hit.hit_limit && !tab.provider.is_empty() && tab.provider != "shell" {
                    let fallback = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or(Duration::ZERO)
                        .as_millis() as u64
                        + 5 * 3600 * 1000;
                    self.left_panel
                        .quota_hits
                        .insert(tab.provider.clone(), hit.resets_at_ms.unwrap_or(fallback));
                }
            }
        }
    }

    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        let mut toggle_left = false;
        let mut toggle_right = false;
        let mut jump_blocked = false;
        let mut spawn_new = false;
        let mut close_active = false;
        let mut select_index: Option<usize> = None;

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
            } else if i.key_pressed(Key::B) {
                toggle_left = true;
            } else if i.key_pressed(Key::Backslash) {
                toggle_right = true;
            } else if i.key_pressed(Key::J) {
                jump_blocked = true;
            } else if i.key_pressed(Key::N) {
                spawn_new = true;
            } else if i.key_pressed(Key::W) {
                close_active = true;
            } else {
                let num_keys = [
                    Key::Num1,
                    Key::Num2,
                    Key::Num3,
                    Key::Num4,
                    Key::Num5,
                    Key::Num6,
                    Key::Num7,
                    Key::Num8,
                    Key::Num9,
                ];
                for (idx, k) in num_keys.iter().enumerate() {
                    if i.key_pressed(*k) {
                        select_index = Some(idx);
                        break;
                    }
                }
            }
        });

        if toggle_left {
            self.state.left_panel_open = !self.state.left_panel_open;
        }
        if toggle_right {
            self.state.right_panel_open = !self.state.right_panel_open;
        }
        if jump_blocked {
            self.jump_next_blocked();
        }
        if spawn_new {
            self.spawn_tab("zsh", "", "shell", None);
        }
        if close_active {
            if let Some(sid) = self.active_tab_id.clone() {
                self.close_tab(&sid);
            }
        }
        if let Some(idx) = select_index {
            if let Some(tab) = self.tabs.get(idx) {
                self.active_tab_id = Some(tab.session_id.clone());
            }
        }
    }
}

impl eframe::App for VexApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background_events();
        self.handle_global_shortcuts(ctx);

        if self.state.left_panel_open {
            let action = render_left_panel(
                ctx,
                &self.tabs,
                self.active_tab_id.as_deref(),
                &self.pty,
                &self.state,
                &mut self.left_panel,
            );

            match action {
                LeftPanelAction::None => {}
                LeftPanelAction::SelectTab(sid) => {
                    self.active_tab_id = Some(sid);
                }
                LeftPanelAction::CloseTab(sid) => {
                    self.close_tab(&sid);
                }
                LeftPanelAction::SpawnPreset {
                    title,
                    cmd,
                    provider,
                } => {
                    self.spawn_tab(&title, &cmd, &provider, None);
                }
                LeftPanelAction::JumpNextBlocked => {
                    self.jump_next_blocked();
                }
                LeftPanelAction::RefreshQuota => {
                    self.trigger_quota_refresh();
                }
            }
        }

        let current_cwd = self.active_cwd();
        if self.state.right_panel_open {
            let action =
                render_right_panel(ctx, &current_cwd, &mut self.state, &mut self.right_panel);
            match action {
                RightPanelAction::None => {}
                RightPanelAction::RefreshRepoData => {
                    self.trigger_repo_refresh(&current_cwd);
                }
                RightPanelAction::OpenFile(rel_path) => {
                    match read_file_content(&current_cwd, &rel_path) {
                        Ok(data) => {
                            if self.right_panel.preview_mode != PreviewMode::Diff {
                                self.right_panel.preview_mode = if is_markdown_path(&rel_path) {
                                    PreviewMode::Rendered
                                } else if !data.diff.trim().is_empty() {
                                    PreviewMode::Diff
                                } else {
                                    PreviewMode::Raw
                                };
                            }
                            self.right_panel.selected_file = Some(rel_path);
                            self.right_panel.preview_data = Some(data);
                        }
                        Err(err) => {
                            self.right_panel.status_message = Some(err);
                        }
                    }
                }
                RightPanelAction::SpawnFromTask { title, prompt } => {
                    self.spawn_tab(&title, "claude", "claude", Some(&current_cwd));
                    if let Some(sid) = self.active_tab_id.clone() {
                        let cmd = format!("{prompt}\r");
                        let _ = self.pty.write(&sid, cmd.as_bytes());
                    }
                }
                RightPanelAction::MergeWorktree {
                    repo_path,
                    branch_name,
                    worktree_path,
                } => match merge_worktree_branch(&repo_path, &branch_name) {
                    Ok(()) => {
                        let _ = remove_git_worktree(
                            &repo_path,
                            &worktree_path,
                            Some(&branch_name),
                            true,
                        );
                        self.right_panel.status_message =
                            Some(format!("Merged {branch_name} & cleaned worktree"));
                        self.trigger_repo_refresh(&repo_path);
                    }
                    Err(err) => {
                        self.right_panel.status_message = Some(format!("Merge failed: {err}"));
                    }
                },
                RightPanelAction::RemoveWorktree {
                    repo_path,
                    worktree_path,
                    branch_name,
                } => match remove_git_worktree(
                    &repo_path,
                    &worktree_path,
                    branch_name.as_deref(),
                    false,
                ) {
                    Ok(()) => {
                        self.right_panel.status_message = Some("Worktree removed".to_string());
                        self.trigger_repo_refresh(&repo_path);
                    }
                    Err(err) => {
                        self.right_panel.status_message = Some(format!("Remove failed: {err}"));
                    }
                },
                RightPanelAction::SaveState => {
                    let _ = save_state(&self.state);
                }
            }
        }

        let active_id = self
            .active_tab_id
            .clone()
            .or_else(|| self.tabs.first().map(|t| t.session_id.clone()));
        let accept_keyboard = !ctx.wants_keyboard_input();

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
                        accept_keyboard,
                    );
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.label("No active agent session (⌘N to spawn)");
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
        if self.right_panel.scratchpad_dirty {
            let _ = save_scratchpad(&self.right_panel.scratchpad);
        }
        self.pty.kill_all();
        let _ = save_state(&self.state);
    }
}
