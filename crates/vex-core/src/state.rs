use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Repository {
    pub id: String,
    pub name: String,
    pub path: String,
    pub branch: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PromptSnippet {
    pub id: String,
    pub title: String,
    pub prompt: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskItem {
    pub id: String,
    pub repo_id: Option<String>,
    pub title: String,
    pub done: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderBudget {
    pub sessions: u64,
    pub active_seconds: u64,
    pub quota_limit: u64,
    pub token_budget_5h: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VexState {
    pub repos: Vec<Repository>,
    pub selected_repo_id: Option<String>,
    pub snippets: Vec<PromptSnippet>,
    pub tasks: Vec<TaskItem>,
    pub provider_budgets: HashMap<String, ProviderBudget>,
    pub terminal_font_size: f32,
    pub left_panel_open: bool,
    pub right_panel_open: bool,
}

impl Default for VexState {
    fn default() -> Self {
        let mut provider_budgets = HashMap::new();
        provider_budgets.insert(
            "claude".to_string(),
            ProviderBudget {
                sessions: 0,
                active_seconds: 0,
                quota_limit: 50,
                token_budget_5h: Some(500_000),
            },
        );
        for id in ["gemini", "agy", "aider", "custom"] {
            provider_budgets.insert(
                id.to_string(),
                ProviderBudget {
                    sessions: 0,
                    active_seconds: 0,
                    quota_limit: 50,
                    token_budget_5h: None,
                },
            );
        }

        Self {
            repos: Vec::new(),
            selected_repo_id: None,
            snippets: default_snippets(),
            tasks: Vec::new(),
            provider_budgets,
            terminal_font_size: 13.0,
            left_panel_open: true,
            right_panel_open: true,
        }
    }
}

pub fn default_snippets() -> Vec<PromptSnippet> {
    vec![
        PromptSnippet {
            id: "preset-review-diff".to_string(),
            title: "Revisar git diff atual".to_string(),
            prompt: "Review the current git diff in this repository, identify any bugs, edge cases, or code quality issues, and summarize your findings.".to_string(),
        },
        PromptSnippet {
            id: "preset-unit-tests".to_string(),
            title: "Criar testes unitários".to_string(),
            prompt: "Write comprehensive unit tests for the recent changes or core modules in this repository and run the test suite to verify they pass.".to_string(),
        },
        PromptSnippet {
            id: "preset-explain-arch".to_string(),
            title: "Explicar arquitetura deste repo".to_string(),
            prompt: "Explore the codebase structure and provide a concise architectural overview, including key modules, data flow, and entry points.".to_string(),
        },
        PromptSnippet {
            id: "preset-fix-build".to_string(),
            title: "Corrigir erros de build/lint".to_string(),
            prompt: "Run the build, typecheck, and lint commands for this project, diagnose any errors or warnings, and fix them cleanly.".to_string(),
        },
    ]
}

/// Returns the `~/.vex` configuration directory path if `$HOME` / `$USERPROFILE` is set.
pub fn vex_config_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|h| PathBuf::from(h).join(".vex"))
}

/// Loads persisted `VexState` from `~/.vex/state.json`, falling back to `Default` if missing/corrupt.
pub fn load_state() -> VexState {
    let Some(dir) = vex_config_dir() else {
        return VexState::default();
    };
    let path = dir.join("state.json");
    let Ok(raw) = fs::read_to_string(path) else {
        return VexState::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

/// Persists `VexState` to `~/.vex/state.json`.
pub fn save_state(state: &VexState) -> Result<(), String> {
    let dir = vex_config_dir().ok_or_else(|| "Could not resolve home directory".to_string())?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create ~/.vex directory: {e}"))?;
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| format!("Failed to serialize state: {e}"))?;
    fs::write(dir.join("state.json"), json)
        .map_err(|e| format!("Failed to write state.json: {e}"))
}

/// Loads the user's persistent Markdown scratchpad from `~/.vex/scratchpad.md`.
pub fn load_scratchpad() -> String {
    let Some(dir) = vex_config_dir() else {
        return String::new();
    };
    fs::read_to_string(dir.join("scratchpad.md")).unwrap_or_default()
}

/// Saves the user's persistent Markdown scratchpad to `~/.vex/scratchpad.md`.
pub fn save_scratchpad(content: &str) -> Result<(), String> {
    let dir = vex_config_dir().ok_or_else(|| "Could not resolve home directory".to_string())?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create ~/.vex directory: {e}"))?;
    fs::write(dir.join("scratchpad.md"), content)
        .map_err(|e| format!("Failed to write scratchpad.md: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vex_state_default_and_serde_roundtrip() {
        let mut state = VexState::default();
        assert_eq!(state.snippets.len(), 4);
        assert_eq!(state.terminal_font_size, 13.0);
        assert!(state.left_panel_open);
        assert!(state.right_panel_open);

        state.tasks.push(TaskItem {
            id: "t1".to_string(),
            repo_id: None,
            title: "Ship Phase 1".to_string(),
            done: false,
        });

        let json = serde_json::to_string(&state).expect("serialize state");
        let decoded: VexState = serde_json::from_str(&json).expect("deserialize state");
        assert_eq!(decoded, state);
    }
}
