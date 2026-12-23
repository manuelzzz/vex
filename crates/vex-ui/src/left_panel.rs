use crate::app::AgentTab;
use crate::theme;
use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke,
    TextEdit, Vec2,
};
use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use vex_core::pty::{AgentRuntimeStatus, PtyManager};
use vex_core::quota::RealProviderWindow;
use vex_core::state::VexState;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabSortMode {
    #[default]
    Created,
    Attention,
    Directory,
}

impl TabSortMode {
    pub fn next(self) -> Self {
        match self {
            Self::Created => Self::Attention,
            Self::Attention => Self::Directory,
            Self::Directory => Self::Created,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Created => "Order: Created",
            Self::Attention => "Order: Needs Input first",
            Self::Directory => "Order: Directory",
        }
    }
}

pub enum LeftPanelAction {
    None,
    SelectTab(String),
    CloseTab(String),
    SpawnPreset {
        title: String,
        cmd: String,
        provider: String,
    },
    JumpNextBlocked,
    RefreshQuota,
}

#[derive(Default)]
pub struct LeftPanelState {
    pub search_query: String,
    pub sort_mode: TabSortMode,
    pub quota_windows: HashMap<String, RealProviderWindow>,
    pub quota_hits: HashMap<String, u64>,
    pub quota_collapsed: bool,
}

pub fn shorten_home_path(path: &str, home: Option<&str>) -> String {
    if let Some(h) = home.filter(|h| !h.is_empty()) {
        if let Some(rest) = path.strip_prefix(h) {
            if rest.is_empty() {
                return "~".to_string();
            }
            if rest.starts_with('/') || rest.starts_with('\\') {
                return format!("~{rest}");
            }
        }
    }
    path.to_string()
}

pub fn format_countdown(ms_remaining: u64) -> String {
    if ms_remaining == 0 {
        return "resetting...".to_string();
    }
    let total_secs = ms_remaining / 1000;
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    if h > 0 {
        format!("{h}h {m}m")
    } else if m > 0 {
        format!("{m}m {s}s")
    } else {
        format!("{s}s")
    }
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_millis() as u64
}

fn status_dot_color(status: AgentRuntimeStatus) -> Color32 {
    match status {
        AgentRuntimeStatus::Starting | AgentRuntimeStatus::WaitingInput => theme::AMBER,
        AgentRuntimeStatus::Running => theme::GREEN,
        AgentRuntimeStatus::Idle => theme::BLUE,
        AgentRuntimeStatus::Exited => theme::FG_MUTED,
        AgentRuntimeStatus::Error => theme::RED,
    }
}

pub fn render_left_panel(
    ctx: &egui::Context,
    tabs: &[AgentTab],
    active_tab_id: Option<&str>,
    pty: &PtyManager,
    state: &VexState,
    panel_state: &mut LeftPanelState,
) -> LeftPanelAction {
    let mut action = LeftPanelAction::None;
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .ok();

    egui::SidePanel::left("vex_left_sidebar")
        .resizable(true)
        .default_width(256.0)
        .min_width(210.0)
        .max_width(380.0)
        .frame(
            Frame::new()
                .fill(theme::BG_SIDEBAR)
                .inner_margin(Margin::same(8))
                .stroke(Stroke::new(1.0_f32, theme::BORDER)),
        )
        .show(ctx, |ui| {
            // Top search bar + sort toggle
            ui.horizontal(|ui| {
                let search_w = (ui.available_width() - 28.0).max(100.0);
                ui.add_sized(
                    [search_w, 24.0],
                    TextEdit::singleline(&mut panel_state.search_query)
                        .hint_text("Search Tabs"),
                );
                if ui
                    .button("↕")
                    .on_hover_text(panel_state.sort_mode.label())
                    .clicked()
                {
                    panel_state.sort_mode = panel_state.sort_mode.next();
                }
            });

            ui.add_space(6.0);

            // Attention Queue banner
            let waiting_count = tabs
                .iter()
                .filter(|t| pty.status(&t.session_id) == AgentRuntimeStatus::WaitingInput)
                .count();
            if waiting_count > 0 {
                let banner = Frame::new()
                    .fill(Color32::from_rgba_premultiplied(0xf9, 0xe2, 0xaf, 0x20))
                    .stroke(Stroke::new(1.0_f32, theme::AMBER))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(8, 5));
                let resp = banner
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "● {waiting_count} waiting for input (⌘J)"
                                ))
                                .color(theme::AMBER)
                                .size(11.0)
                                .strong(),
                            );
                        });
                    })
                    .response
                    .interact(egui::Sense::click());
                if resp.clicked() {
                    action = LeftPanelAction::JumpNextBlocked;
                }
                ui.add_space(6.0);
            }

            // Build filtered + sorted tab list
            let query = panel_state.search_query.trim().to_lowercase();
            let mut visible_tabs: Vec<(usize, &AgentTab, AgentRuntimeStatus)> = tabs
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    query.is_empty()
                        || t.title.to_lowercase().contains(&query)
                        || t.cwd.to_lowercase().contains(&query)
                        || t.shell_cmd.to_lowercase().contains(&query)
                        || t.provider.to_lowercase().contains(&query)
                })
                .map(|(idx, t)| (idx, t, pty.status(&t.session_id)))
                .collect();

            match panel_state.sort_mode {
                TabSortMode::Created => {}
                TabSortMode::Attention => {
                    visible_tabs.sort_by_key(|(idx, _, st)| {
                        let rank = match st {
                            AgentRuntimeStatus::WaitingInput => 0,
                            AgentRuntimeStatus::Running => 1,
                            AgentRuntimeStatus::Idle => 2,
                            _ => 3,
                        };
                        (rank, *idx)
                    });
                }
                TabSortMode::Directory => {
                    visible_tabs.sort_by(|a, b| a.1.cwd.cmp(&b.1.cwd));
                }
            }

            // Reserve space at bottom for quick spawn bar + AI Quota footer
            let footer_reserve = if panel_state.quota_collapsed {
                64.0
            } else {
                200.0
            };
            let list_height = (ui.available_height() - footer_reserve).max(80.0);

            ScrollArea::vertical()
                .max_height(list_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (orig_idx, tab, status) in visible_tabs {
                        let is_active = active_tab_id == Some(tab.session_id.as_str());
                        let bg = if is_active {
                            theme::BG_SURFACE
                        } else {
                            Color32::TRANSPARENT
                        };
                        let border = if is_active {
                            Stroke::new(1.0_f32, theme::INDIGO)
                        } else if status == AgentRuntimeStatus::WaitingInput {
                            Stroke::new(1.0_f32, theme::AMBER)
                        } else {
                            Stroke::NONE
                        };

                        let card = Frame::new()
                            .fill(bg)
                            .stroke(border)
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(8, 6));

                        let mut close_clicked = false;
                        let card_resp = card
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                // Row 1: title + status dot + shortcut + close
                                ui.horizontal(|ui| {
                                    let display_title = if tab.provider != "shell"
                                        && !tab.provider.is_empty()
                                        && tab.title == tab.provider
                                    {
                                        format!("{} ({})", tab.title, tab.provider)
                                    } else {
                                        tab.title.clone()
                                    };
                                    ui.label(
                                        RichText::new(display_title)
                                            .color(theme::FG_PRIMARY)
                                            .size(12.0)
                                            .strong(),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui
                                            .small_button(
                                                RichText::new("×")
                                                    .color(theme::FG_MUTED)
                                                    .size(11.0),
                                            )
                                            .on_hover_text("Close agent (⌘W)")
                                            .clicked()
                                        {
                                            close_clicked = true;
                                        }
                                        if orig_idx < 9 {
                                            ui.label(
                                                RichText::new(format!("⌘{}", orig_idx + 1))
                                                    .color(theme::FG_MUTED)
                                                    .monospace()
                                                    .size(10.5),
                                            );
                                        }
                                        let (dot_rect, _) = ui.allocate_exact_size(
                                            Vec2::splat(8.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(
                                            dot_rect.center(),
                                            4.0,
                                            status_dot_color(status),
                                        );
                                    });
                                });

                                // Row 2: shortened path
                                let short_cwd = shorten_home_path(&tab.cwd, home.as_deref());
                                ui.label(
                                    RichText::new(short_cwd)
                                        .color(theme::FG_MUTED)
                                        .monospace()
                                        .size(10.5),
                                );

                                // Row 3: sub-status
                                let sub_color = if status == AgentRuntimeStatus::WaitingInput {
                                    theme::AMBER
                                } else {
                                    theme::FG_MUTED
                                };
                                ui.label(
                                    RichText::new(format!("{} {}", tab.provider, status.label()))
                                        .color(sub_color)
                                        .size(10.5),
                                );
                            })
                            .response
                            .interact(egui::Sense::click());

                        if close_clicked {
                            action = LeftPanelAction::CloseTab(tab.session_id.clone());
                        } else if card_resp.clicked() {
                            action = LeftPanelAction::SelectTab(tab.session_id.clone());
                        }
                        ui.add_space(3.0);
                    }
                });

            ui.separator();

            // Quick Spawn Bar
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("+ agy").clicked() {
                    action = LeftPanelAction::SpawnPreset {
                        title: "agy".to_string(),
                        cmd: "agy".to_string(),
                        provider: "agy".to_string(),
                    };
                }
                if ui.small_button("+ claude").clicked() {
                    action = LeftPanelAction::SpawnPreset {
                        title: "claude".to_string(),
                        cmd: "claude".to_string(),
                        provider: "claude".to_string(),
                    };
                }
                if ui.small_button("+ gemini").clicked() {
                    action = LeftPanelAction::SpawnPreset {
                        title: "gemini".to_string(),
                        cmd: "gemini".to_string(),
                        provider: "gemini".to_string(),
                    };
                }
                if ui.small_button("+ zsh").clicked() {
                    action = LeftPanelAction::SpawnPreset {
                        title: "zsh".to_string(),
                        cmd: String::new(),
                        provider: "shell".to_string(),
                    };
                }
            });

            ui.separator();

            // Fixed AI Quota Footer (5h Real)
            ui.horizontal(|ui| {
                let arrow = if panel_state.quota_collapsed {
                    "▸"
                } else {
                    "▾"
                };
                if ui
                    .button(
                        RichText::new(format!("{arrow} AI QUOTA (5h Real)"))
                            .color(theme::FG_MUTED)
                            .size(10.5)
                            .strong(),
                    )
                    .clicked()
                {
                    panel_state.quota_collapsed = !panel_state.quota_collapsed;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .small_button("↻")
                        .on_hover_text("Refresh local CLI quota logs")
                        .clicked()
                    {
                        action = LeftPanelAction::RefreshQuota;
                    }
                });
            });

            if !panel_state.quota_collapsed {
                let now_ms = now_epoch_ms();
                let providers = [
                    ("claude", "Claude", theme::AMBER, true),
                    ("agy", "Antigravity", theme::INDIGO, false),
                    ("gemini", "Gemini", theme::BLUE, false),
                ];

                for (id, label, color, uses_tokens) in providers {
                    let budget = state.provider_budgets.get(id);
                    let real = panel_state.quota_windows.get(id);
                    let hit_reset = panel_state
                        .quota_hits
                        .get(id)
                        .copied()
                        .filter(|&ts| ts > now_ms);

                    let pct: u64 = if hit_reset.is_some() {
                        100
                    } else if uses_tokens {
                        let tokens = real.map_or(0, |r| r.tokens_used);
                        let cap = budget
                            .and_then(|b| b.token_budget_5h)
                            .unwrap_or(500_000)
                            .max(1);
                        ((tokens * 100) / cap).min(100)
                    } else {
                        let reqs = real.map_or(0, |r| r.requests_count);
                        let cap = budget.map_or(50, |b| b.quota_limit).max(1);
                        ((reqs * 100) / cap).min(100)
                    };

                    let reset_ms = hit_reset.or_else(|| {
                        real.and_then(|r| r.resets_at_ms)
                            .filter(|&ts| ts > now_ms)
                    });

                    ui.horizontal(|ui| {
                        let (dot_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot_rect.center(), 3.5, color);
                        ui.label(RichText::new(label).color(theme::FG_PRIMARY).size(11.0));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let pct_color = if pct >= 90 {
                                theme::RED
                            } else if pct >= 70 {
                                theme::AMBER
                            } else {
                                theme::FG_PRIMARY
                            };
                            ui.label(
                                RichText::new(format!("{pct}%"))
                                    .color(pct_color)
                                    .monospace()
                                    .size(10.5),
                            );
                            if let Some(ts) = reset_ms {
                                ui.label(
                                    RichText::new(format!(
                                        "Resets {}",
                                        format_countdown(ts.saturating_sub(now_ms))
                                    ))
                                    .color(theme::FG_MUTED)
                                    .monospace()
                                    .size(10.0),
                                );
                            }
                        });
                    });

                    let bar_w = ui.available_width();
                    let (bar_rect, _) =
                        ui.allocate_exact_size(Vec2::new(bar_w, 4.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        bar_rect,
                        CornerRadius::same(2),
                        theme::BG_SURFACE,
                    );
                    if pct > 0 {
                        let fill_w = (bar_rect.width() * (pct as f32 / 100.0)).max(2.0);
                        let fill_rect =
                            egui::Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, 4.0));
                        let bar_color = if pct >= 90 {
                            theme::RED
                        } else if pct >= 70 {
                            theme::AMBER
                        } else {
                            color
                        };
                        ui.painter()
                            .rect_filled(fill_rect, CornerRadius::same(2), bar_color);
                    }
                    ui.add_space(3.0);
                }
            }
        });

    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shorten_home_path_replaces_prefix() {
        assert_eq!(
            shorten_home_path("/Users/mss/Developer/vex", Some("/Users/mss")),
            "~/Developer/vex"
        );
        assert_eq!(shorten_home_path("/Users/mss", Some("/Users/mss")), "~");
        assert_eq!(
            shorten_home_path("/opt/project", Some("/Users/mss")),
            "/opt/project"
        );
    }

    #[test]
    fn format_countdown_formats_hours_minutes_seconds() {
        assert_eq!(format_countdown(0), "resetting...");
        assert_eq!(format_countdown(45_000), "45s");
        assert_eq!(format_countdown(5 * 60_000 + 12_000), "5m 12s");
        assert_eq!(format_countdown(3 * 3600_000 + 14 * 60_000), "3h 14m");
    }
}
