use crate::app::AgentTab;
use crate::theme;
use eframe::egui::{
    self, Align2, CornerRadius, Frame, Margin, RichText, ScrollArea, Stroke, TextEdit,
};
use vex_core::fs::FileTreeNode;
use vex_core::state::VexState;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BroadcastScope {
    #[default]
    Focused,
    All,
}

#[derive(Default)]
pub struct CommandPaletteState {
    pub query: String,
    pub scope: BroadcastScope,
}

pub enum CommandPaletteAction {
    None,
    InjectPrompt {
        prompt: String,
        broadcast_all: bool,
    },
    SelectTab(String),
    OpenFile(String),
    OpenSpawnModal,
    ToggleLeft,
    ToggleRight,
    JumpNextBlocked,
    ToggleShortcuts,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpawnPreset {
    #[default]
    Claude,
    Gemini,
    Agy,
    Aider,
    Custom,
    Shell,
}

impl SpawnPreset {
    pub fn all() -> [Self; 6] {
        [
            Self::Claude,
            Self::Gemini,
            Self::Agy,
            Self::Aider,
            Self::Custom,
            Self::Shell,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Gemini => "Gemini CLI",
            Self::Agy => "Antigravity",
            Self::Aider => "Aider",
            Self::Custom => "Custom",
            Self::Shell => "Plain Shell",
        }
    }

    pub fn cmd(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Gemini => "gemini",
            Self::Agy => "agy",
            Self::Aider => "aider",
            Self::Custom | Self::Shell => "",
        }
    }

    pub fn provider(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Gemini => "gemini",
            Self::Agy => "agy",
            Self::Aider => "aider",
            Self::Custom => "custom",
            Self::Shell => "shell",
        }
    }
}

#[derive(Default)]
pub struct SpawnModalState {
    pub title: String,
    pub cwd: String,
    pub preset: SpawnPreset,
    pub custom_cmd: String,
    pub initial_prompt: String,
    pub isolate_worktree: bool,
    pub error: Option<String>,
}

pub enum SpawnModalAction {
    None,
    Spawn {
        title: String,
        cwd: String,
        cmd: String,
        provider: String,
        initial_prompt: String,
        isolate_worktree: bool,
    },
}

pub fn flatten_tree(nodes: &[FileTreeNode], out: &mut Vec<String>) {
    for node in nodes {
        if node.is_dir {
            if let Some(children) = &node.children {
                flatten_tree(children, out);
            }
        } else {
            out.push(node.path.clone());
        }
    }
}

pub fn render_command_palette(
    ctx: &egui::Context,
    state: &VexState,
    tabs: &[AgentTab],
    repo_tree: &[FileTreeNode],
    palette: &mut CommandPaletteState,
    is_open: &mut bool,
) -> CommandPaletteAction {
    let mut action = CommandPaletteAction::None;

    egui::Window::new("Command Bar (⌘K)")
        .open(is_open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_TOP, [0.0, 64.0])
        .fixed_size([520.0, 420.0])
        .frame(
            Frame::window(&ctx.style())
                .fill(theme::BG_SIDEBAR)
                .stroke(Stroke::new(1.0_f32, theme::INDIGO))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(12)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 120.0).max(160.0);
                let resp = ui.add_sized(
                    [w, 26.0],
                    TextEdit::singleline(&mut palette.query)
                        .hint_text("Search tabs, files, snippets, or commands..."),
                );
                resp.request_focus();

                ui.selectable_value(&mut palette.scope, BroadcastScope::Focused, "Focused");
                ui.selectable_value(&mut palette.scope, BroadcastScope::All, "All");
            });

            ui.separator();

            let q = palette.query.trim().to_lowercase();
            let broadcast_all = palette.scope == BroadcastScope::All;

            ScrollArea::vertical()
                .max_height(350.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if !q.is_empty()
                        && ui
                            .button(
                                RichText::new(format!(
                                    "Send prompt: \"{}\"",
                                    palette.query.trim()
                                ))
                                .color(theme::INDIGO)
                                .size(11.5),
                            )
                            .clicked()
                    {
                        action = CommandPaletteAction::InjectPrompt {
                            prompt: palette.query.trim().to_string(),
                            broadcast_all,
                        };
                    }

                    // Prompt Snippets
                    ui.label(
                        RichText::new("PROMPT SNIPPETS")
                            .color(theme::FG_MUTED)
                            .size(10.0)
                            .strong(),
                    );
                    for snip in &state.snippets {
                        if !q.is_empty()
                            && !snip.title.to_lowercase().contains(&q)
                            && !snip.prompt.to_lowercase().contains(&q)
                        {
                            continue;
                        }
                        if ui
                            .selectable_label(
                                false,
                                RichText::new(&snip.title)
                                    .color(theme::FG_PRIMARY)
                                    .size(11.5),
                            )
                            .on_hover_text(&snip.prompt)
                            .clicked()
                        {
                            action = CommandPaletteAction::InjectPrompt {
                                prompt: snip.prompt.clone(),
                                broadcast_all,
                            };
                        }
                    }

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("AGENT TABS")
                            .color(theme::FG_MUTED)
                            .size(10.0)
                            .strong(),
                    );
                    for tab in tabs {
                        if !q.is_empty()
                            && !tab.title.to_lowercase().contains(&q)
                            && !tab.cwd.to_lowercase().contains(&q)
                        {
                            continue;
                        }
                        if ui
                            .selectable_label(
                                false,
                                RichText::new(format!("{} — {}", tab.title, tab.cwd))
                                    .color(theme::FG_PRIMARY)
                                    .size(11.5),
                            )
                            .clicked()
                        {
                            action = CommandPaletteAction::SelectTab(tab.session_id.clone());
                        }
                    }

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("PROJECT FILES")
                            .color(theme::FG_MUTED)
                            .size(10.0)
                            .strong(),
                    );
                    let mut files = Vec::new();
                    flatten_tree(repo_tree, &mut files);
                    for file in files
                        .into_iter()
                        .filter(|p| q.is_empty() || p.to_lowercase().contains(&q))
                        .take(10)
                    {
                        if ui
                            .selectable_label(
                                false,
                                RichText::new(&file)
                                    .color(theme::BLUE)
                                    .monospace()
                                    .size(11.0),
                            )
                            .clicked()
                        {
                            action = CommandPaletteAction::OpenFile(file);
                        }
                    }

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("QUICK ACTIONS")
                            .color(theme::FG_MUTED)
                            .size(10.0)
                            .strong(),
                    );
                    let actions = [
                        ("Spawn New Agent (⌘N)", CommandPaletteAction::OpenSpawnModal),
                        ("Toggle Left Sidebar (⌘B)", CommandPaletteAction::ToggleLeft),
                        ("Toggle Right Panel (⌘\\)", CommandPaletteAction::ToggleRight),
                        (
                            "Jump to Next Blocked Agent (⌘J)",
                            CommandPaletteAction::JumpNextBlocked,
                        ),
                        ("Keyboard Shortcuts (⌘/)", CommandPaletteAction::ToggleShortcuts),
                    ];
                    for (label, act) in actions {
                        if !q.is_empty() && !label.to_lowercase().contains(&q) {
                            continue;
                        }
                        if ui
                            .selectable_label(
                                false,
                                RichText::new(label).color(theme::FG_PRIMARY).size(11.5),
                            )
                            .clicked()
                        {
                            action = act;
                        }
                    }
                });
        });

    action
}

pub fn render_spawn_modal(
    ctx: &egui::Context,
    state: &VexState,
    modal: &mut SpawnModalState,
    is_open: &mut bool,
) -> SpawnModalAction {
    let mut action = SpawnModalAction::None;
    let mut close_requested = false;

    egui::Window::new("Spawn Agent (⌘N)")
        .open(is_open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .fixed_size([460.0, 360.0])
        .frame(
            Frame::window(&ctx.style())
                .fill(theme::BG_SIDEBAR)
                .stroke(Stroke::new(1.0_f32, theme::INDIGO))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(14)),
        )
        .show(ctx, |ui| {
            ui.label(RichText::new("Agent Preset").color(theme::FG_MUTED).size(11.0));
            ui.horizontal_wrapped(|ui| {
                for preset in SpawnPreset::all() {
                    if ui
                        .selectable_label(modal.preset == preset, preset.label())
                        .clicked()
                    {
                        modal.preset = preset;
                    }
                }
            });

            ui.add_space(6.0);
            ui.label(
                RichText::new("Working Directory")
                    .color(theme::FG_MUTED)
                    .size(11.0),
            );
            ui.add_sized(
                [ui.available_width(), 24.0],
                TextEdit::singleline(&mut modal.cwd).font(egui::TextStyle::Monospace),
            );
            if !state.repos.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for repo in &state.repos {
                        if ui.small_button(&repo.name).clicked() {
                            modal.cwd = repo.path.clone();
                        }
                    }
                });
            }

            ui.add_space(6.0);
            ui.label(
                RichText::new("Task / Tab Label")
                    .color(theme::FG_MUTED)
                    .size(11.0),
            );
            ui.add_sized(
                [ui.available_width(), 24.0],
                TextEdit::singleline(&mut modal.title).hint_text("e.g. Auth Refactor"),
            );

            if modal.preset == SpawnPreset::Custom {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Custom Command")
                        .color(theme::FG_MUTED)
                        .size(11.0),
                );
                ui.add_sized(
                    [ui.available_width(), 24.0],
                    TextEdit::singleline(&mut modal.custom_cmd)
                        .font(egui::TextStyle::Monospace)
                        .hint_text("e.g. codex, opencode, npm run dev"),
                );
            }

            ui.add_space(6.0);
            ui.label(
                RichText::new("Initial Prompt (optional)")
                    .color(theme::FG_MUTED)
                    .size(11.0),
            );
            ui.add_sized(
                [ui.available_width(), 56.0],
                TextEdit::multiline(&mut modal.initial_prompt)
                    .hint_text("Optional prompt injected after startup..."),
            );

            ui.add_space(6.0);
            ui.checkbox(
                &mut modal.isolate_worktree,
                "Isolate in Git Worktree (.vex/worktrees/)",
            );

            if let Some(err) = &modal.error {
                ui.add_space(4.0);
                ui.label(RichText::new(err).color(theme::RED).size(11.0));
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    close_requested = true;
                }
                let can_submit = !modal.cwd.trim().is_empty()
                    && (modal.preset != SpawnPreset::Custom || !modal.custom_cmd.trim().is_empty());
                ui.add_enabled_ui(can_submit, |ui| {
                    if ui.button("Spawn Agent").clicked() {
                        let cmd = if modal.preset == SpawnPreset::Custom {
                            modal.custom_cmd.trim().to_string()
                        } else {
                            modal.preset.cmd().to_string()
                        };
                        let title = if modal.title.trim().is_empty() {
                            modal.preset.label().to_string()
                        } else {
                            modal.title.trim().to_string()
                        };
                        action = SpawnModalAction::Spawn {
                            title,
                            cwd: modal.cwd.trim().to_string(),
                            cmd,
                            provider: modal.preset.provider().to_string(),
                            initial_prompt: modal.initial_prompt.trim().to_string(),
                            isolate_worktree: modal.isolate_worktree,
                        };
                    }
                });
            });
        });

    if close_requested {
        *is_open = false;
    }

    action
}

pub fn render_shortcuts_modal(ctx: &egui::Context, is_open: &mut bool) {
    let shortcuts = [
        ("⌘1 .. ⌘9", "Switch directly to Agent Tab #1–#9"),
        ("⌘J", "Jump to next agent waiting for input"),
        ("⌘N", "Open Spawn Agent modal"),
        ("⌘W", "Close active agent tab"),
        ("⌘K", "Open Command Bar (Snippets, Files, Actions)"),
        ("⌘B", "Toggle left sidebar"),
        ("⌘\\", "Toggle right panel (Files, Git, Tasks, Cal)"),
        ("⌘+ / ⌘- / ⌘0", "Zoom / reset terminal font size"),
        ("⌘C / ⌘V", "Copy selection / Paste into terminal"),
        ("⌘/", "Toggle this keyboard shortcuts reference"),
    ];

    egui::Window::new("Keyboard Shortcuts (⌘/)")
        .open(is_open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .fixed_size([400.0, 290.0])
        .frame(
            Frame::window(&ctx.style())
                .fill(theme::BG_SIDEBAR)
                .stroke(Stroke::new(1.0_f32, theme::BORDER))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(14)),
        )
        .show(ctx, |ui| {
            for (keys, desc) in shortcuts {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{keys:<14}"))
                            .color(theme::INDIGO)
                            .monospace()
                            .size(11.5)
                            .strong(),
                    );
                    ui.label(RichText::new(desc).color(theme::FG_PRIMARY).size(11.5));
                });
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatten_tree_collects_only_files() {
        let tree = vec![
            FileTreeNode {
                name: "src".to_string(),
                path: "src".to_string(),
                is_dir: true,
                children: Some(vec![FileTreeNode {
                    name: "main.rs".to_string(),
                    path: "src/main.rs".to_string(),
                    is_dir: false,
                    children: None,
                }]),
            },
            FileTreeNode {
                name: "README.md".to_string(),
                path: "README.md".to_string(),
                is_dir: false,
                children: None,
            },
        ];

        let mut out = Vec::new();
        flatten_tree(&tree, &mut out);
        assert_eq!(out, vec!["src/main.rs", "README.md"]);
    }
}
