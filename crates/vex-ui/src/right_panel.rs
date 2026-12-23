use crate::preview::{render_file_preview, PreviewMode};
use crate::theme;
use chrono::{Datelike, Local};
use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke,
    TextEdit,
};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use uuid::Uuid;
use vex_core::calendar::{build_month_grid, load_agenda, save_agenda, AgendaEvent};
use vex_core::fs::{FilePreviewData, FileTreeNode};
use vex_core::git::{GitDiffStats, WorktreeInfo};
use vex_core::state::{load_scratchpad, save_scratchpad, TaskItem, VexState};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RightTab {
    #[default]
    Files,
    Git,
    Tasks,
    Calendar,
}

pub enum RightPanelAction {
    None,
    RefreshRepoData,
    OpenFile(String),
    SpawnFromTask {
        title: String,
        prompt: String,
    },
    MergeWorktree {
        repo_path: String,
        branch_name: String,
        worktree_path: String,
    },
    RemoveWorktree {
        repo_path: String,
        worktree_path: String,
        branch_name: Option<String>,
    },
    SaveState,
}

pub struct RightPanelState {
    pub active_tab: RightTab,
    pub file_filter: String,
    pub modified_only: bool,
    pub repo_tree: Vec<FileTreeNode>,
    pub git_status: HashMap<String, String>,
    pub selected_file: Option<String>,
    pub preview_data: Option<FilePreviewData>,
    pub preview_mode: PreviewMode,
    pub expanded_dirs: HashSet<String>,
    pub branch: String,
    pub diff_stats: GitDiffStats,
    pub worktrees: Vec<WorktreeInfo>,
    pub status_message: Option<String>,
    pub new_task_title: String,
    pub scratchpad: String,
    pub scratchpad_dirty: bool,
    pub last_scratchpad_edit: Instant,
    pub cal_year: i32,
    pub cal_month: u32,
    pub selected_date: String,
    pub agenda: Vec<AgendaEvent>,
    pub new_event_time: String,
    pub new_event_title: String,
    pub pomodoro_running: bool,
    pub pomodoro_remaining_secs: u64,
    pub pomodoro_last_tick: Instant,
}

impl RightPanelState {
    pub fn new() -> Self {
        let today = Local::now().date_naive();
        Self {
            active_tab: RightTab::Files,
            file_filter: String::new(),
            modified_only: false,
            repo_tree: Vec::new(),
            git_status: HashMap::new(),
            selected_file: None,
            preview_data: None,
            preview_mode: PreviewMode::Raw,
            expanded_dirs: HashSet::new(),
            branch: String::new(),
            diff_stats: GitDiffStats {
                files_changed: 0,
                insertions: 0,
                deletions: 0,
            },
            worktrees: Vec::new(),
            status_message: None,
            new_task_title: String::new(),
            scratchpad: load_scratchpad(),
            scratchpad_dirty: false,
            last_scratchpad_edit: Instant::now(),
            cal_year: today.year(),
            cal_month: today.month(),
            selected_date: today.format("%Y-%m-%d").to_string(),
            agenda: load_agenda(),
            new_event_time: "14:00".to_string(),
            new_event_title: String::new(),
            pomodoro_running: false,
            pomodoro_remaining_secs: 25 * 60,
            pomodoro_last_tick: Instant::now(),
        }
    }

    pub fn tick_timers(&mut self) {
        if self.scratchpad_dirty
            && self.last_scratchpad_edit.elapsed() >= Duration::from_secs(1)
            && save_scratchpad(&self.scratchpad).is_ok()
        {
            self.scratchpad_dirty = false;
        }

        if self.pomodoro_running && self.pomodoro_last_tick.elapsed() >= Duration::from_secs(1) {
            let elapsed = self.pomodoro_last_tick.elapsed().as_secs();
            self.pomodoro_last_tick = Instant::now();
            self.pomodoro_remaining_secs = self.pomodoro_remaining_secs.saturating_sub(elapsed);
            if self.pomodoro_remaining_secs == 0 {
                self.pomodoro_running = false;
            }
        }
    }
}

pub fn render_right_panel(
    ctx: &egui::Context,
    active_cwd: &str,
    state: &mut VexState,
    panel: &mut RightPanelState,
) -> RightPanelAction {
    panel.tick_timers();
    let mut action = RightPanelAction::None;

    egui::SidePanel::right("vex_right_drawer")
        .resizable(true)
        .default_width(340.0)
        .min_width(260.0)
        .max_width(580.0)
        .frame(
            Frame::new()
                .fill(theme::BG_SIDEBAR)
                .inner_margin(Margin::same(8))
                .stroke(Stroke::new(1.0_f32, theme::BORDER)),
        )
        .show(ctx, |ui| {
            // Top tab switcher
            ui.horizontal(|ui| {
                let tabs = [
                    (RightTab::Files, "Files"),
                    (RightTab::Git, "Git"),
                    (RightTab::Tasks, "Tasks"),
                    (RightTab::Calendar, "Cal"),
                ];
                for (tab, label) in tabs {
                    if ui
                        .selectable_label(panel.active_tab == tab, label)
                        .clicked()
                    {
                        panel.active_tab = tab;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .small_button("↻")
                        .on_hover_text("Refresh repository & git status")
                        .clicked()
                    {
                        action = RightPanelAction::RefreshRepoData;
                    }
                });
            });

            ui.separator();

            if let Some(msg) = &panel.status_message.clone() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(msg).color(theme::AMBER).size(10.5));
                    if ui.small_button("×").clicked() {
                        panel.status_message = None;
                    }
                });
                ui.separator();
            }

            match panel.active_tab {
                RightTab::Files => render_files_tab(ui, panel, &mut action),
                RightTab::Git => render_git_tab(ui, active_cwd, panel, &mut action),
                RightTab::Tasks => render_tasks_tab(ui, state, panel, &mut action),
                RightTab::Calendar => render_calendar_tab(ui, panel),
            }
        });

    action
}

fn git_badge_color(code: &str) -> Color32 {
    match code {
        "M" => theme::AMBER,
        "U" | "A" => theme::GREEN,
        "D" => theme::RED,
        "R" => theme::BLUE,
        _ => theme::FG_MUTED,
    }
}

fn render_files_tab(
    ui: &mut egui::Ui,
    panel: &mut RightPanelState,
    action: &mut RightPanelAction,
) {
    ui.horizontal(|ui| {
        let filter_w = (ui.available_width() - 74.0).max(80.0);
        ui.add_sized(
            [filter_w, 22.0],
            TextEdit::singleline(&mut panel.file_filter).hint_text("Filter files..."),
        );
        if ui
            .selectable_label(panel.modified_only, "Modified")
            .clicked()
        {
            panel.modified_only = !panel.modified_only;
        }
    });

    ui.add_space(4.0);

    let has_preview = panel.selected_file.is_some() && panel.preview_data.is_some();
    let tree_height = if has_preview {
        (ui.available_height() * 0.42).max(120.0)
    } else {
        ui.available_height()
    };

    let filter = panel.file_filter.trim().to_lowercase();
    let auto_expand = !filter.is_empty() || panel.modified_only;

    ScrollArea::vertical()
        .id_salt("vex_file_tree_scroll")
        .max_height(tree_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let nodes = panel.repo_tree.clone();
            render_tree_nodes(
                ui,
                &nodes,
                0,
                &filter,
                panel.modified_only,
                auto_expand,
                &panel.git_status,
                &mut panel.expanded_dirs,
                panel.selected_file.as_deref(),
                action,
            );
        });

    if let (Some(path), Some(data)) = (panel.selected_file.clone(), panel.preview_data.clone()) {
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(&path)
                    .color(theme::INDIGO)
                    .monospace()
                    .size(11.0)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("×").clicked() {
                    panel.selected_file = None;
                    panel.preview_data = None;
                }
            });
        });
        render_file_preview(ui, &path, &data, &mut panel.preview_mode);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_tree_nodes(
    ui: &mut egui::Ui,
    nodes: &[FileTreeNode],
    depth: usize,
    filter: &str,
    modified_only: bool,
    auto_expand: bool,
    git_status: &HashMap<String, String>,
    expanded_dirs: &mut HashSet<String>,
    selected_file: Option<&str>,
    action: &mut RightPanelAction,
) {
    for node in nodes {
        if node.is_dir {
            if !node_matches_filter(node, filter, modified_only, git_status) {
                continue;
            }
            let is_open = auto_expand || expanded_dirs.contains(&node.path);
            let arrow = if is_open { "▾" } else { "▸" };
            ui.horizontal(|ui| {
                ui.add_space(depth as f32 * 10.0);
                if ui
                    .selectable_label(
                        false,
                        RichText::new(format!("{arrow} {}/", node.name))
                            .color(theme::FG_PRIMARY)
                            .size(11.5),
                    )
                    .clicked()
                {
                    if is_open {
                        expanded_dirs.remove(&node.path);
                    } else {
                        expanded_dirs.insert(node.path.clone());
                    }
                }
            });

            if is_open {
                if let Some(children) = &node.children {
                    render_tree_nodes(
                        ui,
                        children,
                        depth + 1,
                        filter,
                        modified_only,
                        auto_expand,
                        git_status,
                        expanded_dirs,
                        selected_file,
                        action,
                    );
                }
            }
        } else {
            let matches_q = filter.is_empty() || node.path.to_lowercase().contains(filter);
            let status_code = git_status.get(&node.path);
            let matches_mod = !modified_only || status_code.is_some();
            if !matches_q || !matches_mod {
                continue;
            }

            let is_selected = selected_file == Some(node.path.as_str());
            ui.horizontal(|ui| {
                ui.add_space(depth as f32 * 10.0 + 10.0);
                let label_color = if is_selected {
                    theme::INDIGO
                } else if status_code.is_some() {
                    theme::FG_PRIMARY
                } else {
                    theme::FG_MUTED
                };
                if ui
                    .selectable_label(
                        is_selected,
                        RichText::new(&node.name).color(label_color).size(11.5),
                    )
                    .clicked()
                {
                    *action = RightPanelAction::OpenFile(node.path.clone());
                }
                if let Some(code) = status_code {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(code)
                                .color(git_badge_color(code))
                                .monospace()
                                .size(10.5)
                                .strong(),
                        );
                    });
                }
            });
        }
    }
}

fn node_matches_filter(
    node: &FileTreeNode,
    filter: &str,
    modified_only: bool,
    git_status: &HashMap<String, String>,
) -> bool {
    if !node.is_dir {
        let q_ok = filter.is_empty() || node.path.to_lowercase().contains(filter);
        let m_ok = !modified_only || git_status.contains_key(&node.path);
        return q_ok && m_ok;
    }
    node.children.as_ref().is_some_and(|children| {
        children
            .iter()
            .any(|c| node_matches_filter(c, filter, modified_only, git_status))
    })
}

fn render_git_tab(
    ui: &mut egui::Ui,
    active_cwd: &str,
    panel: &mut RightPanelState,
    action: &mut RightPanelAction,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Branch:").color(theme::FG_MUTED).size(11.5));
        let branch_label = if panel.branch.is_empty() {
            "unknown"
        } else {
            &panel.branch
        };
        ui.label(
            RichText::new(branch_label)
                .color(theme::INDIGO)
                .monospace()
                .size(11.5)
                .strong(),
        );
    });

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{} files changed", panel.diff_stats.files_changed))
                .color(theme::FG_MUTED)
                .size(11.0),
        );
        ui.label(
            RichText::new(format!("+{}", panel.diff_stats.insertions))
                .color(theme::GREEN)
                .monospace()
                .size(11.0),
        );
        ui.label(
            RichText::new(format!("-{}", panel.diff_stats.deletions))
                .color(theme::RED)
                .monospace()
                .size(11.0),
        );
    });

    ui.separator();
    ui.label(
        RichText::new("Changed Files")
            .color(theme::FG_PRIMARY)
            .size(11.5)
            .strong(),
    );

    let mut entries: Vec<(String, String)> = panel
        .git_status
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    ScrollArea::vertical()
        .id_salt("vex_git_changes")
        .max_height(180.0)
        .show(ui, |ui| {
            if entries.is_empty() {
                ui.label(
                    RichText::new("Working tree is clean.")
                        .color(theme::FG_MUTED)
                        .size(11.0),
                );
            } else {
                for (file_path, code) in entries {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&code)
                                .color(git_badge_color(&code))
                                .monospace()
                                .size(10.5)
                                .strong(),
                        );
                        if ui
                            .selectable_label(
                                false,
                                RichText::new(&file_path)
                                    .color(theme::FG_PRIMARY)
                                    .monospace()
                                    .size(11.0),
                            )
                            .clicked()
                        {
                            panel.active_tab = RightTab::Files;
                            panel.preview_mode = PreviewMode::Diff;
                            *action = RightPanelAction::OpenFile(file_path);
                        }
                    });
                }
            }
        });

    ui.separator();
    ui.label(
        RichText::new("Vex Worktrees")
            .color(theme::FG_PRIMARY)
            .size(11.5)
            .strong(),
    );

    ScrollArea::vertical()
        .id_salt("vex_git_worktrees")
        .show(ui, |ui| {
            if panel.worktrees.is_empty() {
                ui.label(
                    RichText::new("No active Vex worktrees.")
                        .color(theme::FG_MUTED)
                        .size(11.0),
                );
            } else {
                for wt in &panel.worktrees {
                    let wt_frame = Frame::new()
                        .fill(theme::BG_SURFACE)
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(6));
                    wt_frame.show(ui, |ui| {
                        ui.label(
                            RichText::new(&wt.branch_name)
                                .color(theme::INDIGO)
                                .monospace()
                                .size(11.0)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(&wt.worktree_path)
                                .color(theme::FG_MUTED)
                                .monospace()
                                .size(10.0),
                        );
                        ui.horizontal(|ui| {
                            if ui.small_button("Merge & Cleanup").clicked() {
                                *action = RightPanelAction::MergeWorktree {
                                    repo_path: active_cwd.to_string(),
                                    branch_name: wt.branch_name.clone(),
                                    worktree_path: wt.worktree_path.clone(),
                                };
                            }
                            if ui.small_button("Remove").clicked() {
                                *action = RightPanelAction::RemoveWorktree {
                                    repo_path: active_cwd.to_string(),
                                    worktree_path: wt.worktree_path.clone(),
                                    branch_name: Some(wt.branch_name.clone()),
                                };
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
            }
        });
}

fn render_tasks_tab(
    ui: &mut egui::Ui,
    state: &mut VexState,
    panel: &mut RightPanelState,
    action: &mut RightPanelAction,
) {
    ui.label(
        RichText::new("Task Queue")
            .color(theme::FG_PRIMARY)
            .size(11.5)
            .strong(),
    );

    ui.horizontal(|ui| {
        let input_w = (ui.available_width() - 32.0).max(80.0);
        let resp = ui.add_sized(
            [input_w, 22.0],
            TextEdit::singleline(&mut panel.new_task_title).hint_text("Add task..."),
        );
        let enter_pressed = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.small_button("+").clicked() || enter_pressed)
            && !panel.new_task_title.trim().is_empty()
        {
            state.tasks.push(TaskItem {
                id: Uuid::new_v4().to_string(),
                repo_id: state.selected_repo_id.clone(),
                title: panel.new_task_title.trim().to_string(),
                done: false,
            });
            panel.new_task_title.clear();
            *action = RightPanelAction::SaveState;
        }
    });

    ui.add_space(4.0);

    let mut remove_idx: Option<usize> = None;
    let mut changed = false;

    ScrollArea::vertical()
        .id_salt("vex_tasks_scroll")
        .max_height(180.0)
        .show(ui, |ui| {
            if state.tasks.is_empty() {
                ui.label(
                    RichText::new("No tasks queued.")
                        .color(theme::FG_MUTED)
                        .size(11.0),
                );
            } else {
                for (idx, task) in state.tasks.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut task.done, "").changed() {
                            changed = true;
                        }
                        let text = RichText::new(&task.title)
                            .color(if task.done {
                                theme::FG_MUTED
                            } else {
                                theme::FG_PRIMARY
                            })
                            .size(11.5);
                        ui.label(text);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("×").clicked() {
                                remove_idx = Some(idx);
                            }
                            if ui
                                .small_button("Spawn")
                                .on_hover_text("Spawn agent with this task as prompt")
                                .clicked()
                            {
                                *action = RightPanelAction::SpawnFromTask {
                                    title: task.title.clone(),
                                    prompt: task.title.clone(),
                                };
                            }
                        });
                    });
                }
            }
        });

    if let Some(idx) = remove_idx {
        state.tasks.remove(idx);
        changed = true;
    }
    if changed && matches!(*action, RightPanelAction::None) {
        *action = RightPanelAction::SaveState;
    }

    ui.separator();
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Scratchpad (~/.vex/scratchpad.md)")
                .color(theme::FG_PRIMARY)
                .size(11.5)
                .strong(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let status_txt = if panel.scratchpad_dirty {
                "unsaved"
            } else {
                "saved"
            };
            ui.label(
                RichText::new(status_txt)
                    .color(if panel.scratchpad_dirty {
                        theme::AMBER
                    } else {
                        theme::GREEN
                    })
                    .size(10.0),
            );
        });
    });

    ScrollArea::vertical()
        .id_salt("vex_scratchpad_scroll")
        .show(ui, |ui| {
            let resp = ui.add_sized(
                [ui.available_width(), ui.available_height().max(160.0)],
                TextEdit::multiline(&mut panel.scratchpad)
                    .font(egui::TextStyle::Monospace)
                    .hint_text("Notes, stack traces, prompt drafts..."),
            );
            if resp.changed() {
                panel.scratchpad_dirty = true;
                panel.last_scratchpad_edit = Instant::now();
            }
        });
}

fn render_calendar_tab(ui: &mut egui::Ui, panel: &mut RightPanelState) {
    let today = Local::now().date_naive();
    let today_iso = today.format("%Y-%m-%d").to_string();

    ui.horizontal(|ui| {
        if ui.small_button("<").clicked() {
            if panel.cal_month == 1 {
                panel.cal_month = 12;
                panel.cal_year -= 1;
            } else {
                panel.cal_month -= 1;
            }
        }
        ui.label(
            RichText::new(format!("{:04}-{:02}", panel.cal_year, panel.cal_month))
                .color(theme::FG_PRIMARY)
                .monospace()
                .size(12.0)
                .strong(),
        );
        if ui.small_button(">").clicked() {
            if panel.cal_month == 12 {
                panel.cal_month = 1;
                panel.cal_year += 1;
            } else {
                panel.cal_month += 1;
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("Today").clicked() {
                panel.cal_year = today.year();
                panel.cal_month = today.month();
                panel.selected_date = today_iso;
            }
        });
    });

    ui.add_space(4.0);

    let grid = build_month_grid(panel.cal_year, panel.cal_month, today);
    let event_dates: HashSet<&str> = panel.agenda.iter().map(|e| e.date_iso.as_str()).collect();

    egui::Grid::new("vex_calendar_grid")
        .num_columns(7)
        .spacing([4.0, 4.0])
        .show(ui, |ui| {
            for hdr in ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] {
                ui.label(
                    RichText::new(hdr)
                        .color(theme::FG_MUTED)
                        .monospace()
                        .size(10.5),
                );
            }
            ui.end_row();

            for (idx, cell) in grid.iter().enumerate() {
                let is_selected = cell.date_iso == panel.selected_date;
                let has_event = event_dates.contains(cell.date_iso.as_str());
                let label = if has_event {
                    format!("{:>2}•", cell.day)
                } else {
                    format!("{:>2} ", cell.day)
                };

                let color = if is_selected {
                    theme::INDIGO
                } else if cell.is_today {
                    theme::GREEN
                } else if cell.is_current_month {
                    theme::FG_PRIMARY
                } else {
                    theme::FG_MUTED
                };

                if ui
                    .selectable_label(
                        is_selected,
                        RichText::new(label).color(color).monospace().size(11.0),
                    )
                    .clicked()
                {
                    panel.selected_date = cell.date_iso.clone();
                }

                if (idx + 1) % 7 == 0 {
                    ui.end_row();
                }
            }
        });

    ui.separator();
    ui.label(
        RichText::new(format!("Agenda ({})", panel.selected_date))
            .color(theme::FG_PRIMARY)
            .size(11.5)
            .strong(),
    );

    ui.horizontal(|ui| {
        ui.add_sized(
            [48.0, 22.0],
            TextEdit::singleline(&mut panel.new_event_time).hint_text("14:00"),
        );
        let title_w = (ui.available_width() - 32.0).max(80.0);
        ui.add_sized(
            [title_w, 22.0],
            TextEdit::singleline(&mut panel.new_event_title).hint_text("Event title..."),
        );
        if ui.small_button("+").clicked() && !panel.new_event_title.trim().is_empty() {
            panel.agenda.push(AgendaEvent {
                id: Uuid::new_v4().to_string(),
                date_iso: panel.selected_date.clone(),
                time: panel.new_event_time.trim().to_string(),
                title: panel.new_event_title.trim().to_string(),
            });
            panel.new_event_title.clear();
            let _ = save_agenda(&panel.agenda);
        }
    });

    let mut remove_event_id: Option<String> = None;
    ScrollArea::vertical()
        .id_salt("vex_agenda_scroll")
        .max_height(120.0)
        .show(ui, |ui| {
            let day_events: Vec<&AgendaEvent> = panel
                .agenda
                .iter()
                .filter(|e| e.date_iso == panel.selected_date)
                .collect();
            if day_events.is_empty() {
                ui.label(
                    RichText::new("No events for this day.")
                        .color(theme::FG_MUTED)
                        .size(11.0),
                );
            } else {
                for ev in day_events {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&ev.time)
                                .color(theme::INDIGO)
                                .monospace()
                                .size(11.0),
                        );
                        ui.label(RichText::new(&ev.title).color(theme::FG_PRIMARY).size(11.5));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("×").clicked() {
                                remove_event_id = Some(ev.id.clone());
                            }
                        });
                    });
                }
            }
        });

    if let Some(id) = remove_event_id {
        panel.agenda.retain(|e| e.id != id);
        let _ = save_agenda(&panel.agenda);
    }

    ui.separator();
    // Pomodoro Timer
    let mins = panel.pomodoro_remaining_secs / 60;
    let secs = panel.pomodoro_remaining_secs % 60;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Pomodoro").color(theme::FG_MUTED).size(11.5));
        ui.label(
            RichText::new(format!("{mins:02}:{secs:02}"))
                .color(if panel.pomodoro_running {
                    theme::GREEN
                } else {
                    theme::FG_PRIMARY
                })
                .monospace()
                .size(13.0)
                .strong(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("Reset").clicked() {
                panel.pomodoro_running = false;
                panel.pomodoro_remaining_secs = 25 * 60;
            }
            let toggle_label = if panel.pomodoro_running {
                "Pause"
            } else {
                "Start"
            };
            if ui.small_button(toggle_label).clicked() {
                panel.pomodoro_running = !panel.pomodoro_running;
                panel.pomodoro_last_tick = Instant::now();
            }
        });
    });
}
