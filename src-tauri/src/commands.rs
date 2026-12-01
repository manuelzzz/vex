use crate::pty::PtyManager;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, State};

const IGNORED_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    "target",
    ".next",
    "dist",
    ".vex",
    ".turbo",
    "__pycache__",
];

const MAX_TREE_DEPTH: usize = 10;
const MAX_PREVIEW_BYTES: usize = 512 * 1024;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileTreeNode {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub children: Option<Vec<FileTreeNode>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilePreviewData {
    pub content: String,
    pub diff: String,
    pub is_binary: bool,
    pub truncated: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeInfo {
    pub worktree_path: String,
    pub branch_name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitDiffStats {
    pub files_changed: u64,
    pub insertions: u64,
    pub deletions: u64,
}

/// Spawns a new PTY session for an agent in the target repository directory.
#[tauri::command]
pub async fn spawn_agent_session(
    app: AppHandle,
    pty_manager: State<'_, PtyManager>,
    session_id: String,
    cwd: String,
    shell_cmd: Option<String>,
) -> Result<(), String> {
    pty_manager.spawn_session(app, session_id, cwd, shell_cmd)
}

/// Writes user input or commands into an active agent PTY session.
#[tauri::command]
pub async fn write_to_session(
    pty_manager: State<'_, PtyManager>,
    session_id: String,
    data: String,
) -> Result<(), String> {
    pty_manager.write(&session_id, &data)
}

/// Resizes an active PTY session to match its frontend terminal viewport.
#[tauri::command]
pub async fn resize_session(
    pty_manager: State<'_, PtyManager>,
    session_id: String,
    rows: u16,
    cols: u16,
) -> Result<(), String> {
    pty_manager.resize(&session_id, rows, cols)
}

/// Cleanly terminates an active agent PTY session.
#[tauri::command]
pub async fn kill_session(
    pty_manager: State<'_, PtyManager>,
    session_id: String,
) -> Result<(), String> {
    pty_manager.kill(&session_id)
}

/// Resolves the current Git branch name for a repository path, if available.
#[tauri::command]
pub async fn get_git_branch(path: String) -> Result<String, String> {
    let repo_path = Path::new(&path);
    if !repo_path.exists() || !repo_path.is_dir() {
        return Err(format!("Directory does not exist: {path}"));
    }

    let output = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(repo_path)
        .output()
        .map_err(|e| format!("Failed to run git: {e}"))?;

    if !output.status.success() {
        return Ok("no-git".to_string());
    }

    let branch = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if branch.is_empty() {
        Ok("HEAD".to_string())
    } else {
        Ok(branch)
    }
}

/// Returns the hierarchical file tree for a repository, ignoring heavy build/vendor folders.
#[tauri::command]
pub async fn get_repo_tree(path: String) -> Result<Vec<FileTreeNode>, String> {
    let root = Path::new(&path);
    if !root.exists() || !root.is_dir() {
        return Err(format!("Directory does not exist: {path}"));
    }

    let mut count = 0usize;
    read_dir_recursive(root, root, 0, &mut count)
}

fn read_dir_recursive(
    root: &Path,
    dir: &Path,
    depth: usize,
    total_nodes: &mut usize,
) -> Result<Vec<FileTreeNode>, String> {
    if depth > MAX_TREE_DEPTH || *total_nodes > 5000 {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(dir).map_err(|e| format!("Failed to read directory: {e}"))?;
    let mut dirs = Vec::new();
    let mut files = Vec::new();

    for entry in entries.flatten() {
        let file_name = entry.file_name().to_string_lossy().to_string();
        if file_name == ".DS_Store" {
            continue;
        }

        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };

        // Avoid following symlinks to prevent cycles.
        if file_type.is_symlink() {
            continue;
        }

        let is_dir = file_type.is_dir();
        if is_dir && IGNORED_DIRS.contains(&file_name.as_str()) {
            continue;
        }

        let entry_path = entry.path();
        let rel_path = entry_path
            .strip_prefix(root)
            .unwrap_or(&entry_path)
            .to_string_lossy()
            .replace('\\', "/");

        *total_nodes += 1;
        if *total_nodes > 5000 {
            break;
        }

        if is_dir {
            let children = read_dir_recursive(root, &entry_path, depth + 1, total_nodes)?;
            dirs.push(FileTreeNode {
                name: file_name,
                path: rel_path,
                is_dir: true,
                children: Some(children),
            });
        } else {
            files.push(FileTreeNode {
                name: file_name,
                path: rel_path,
                is_dir: false,
                children: None,
            });
        }
    }

    dirs.sort_by_key(|a| a.name.to_lowercase());
    files.sort_by_key(|a| a.name.to_lowercase());
    dirs.extend(files);
    Ok(dirs)
}

/// Parses `git status --porcelain` into a map of relative path -> single-letter status (`M`, `U`, `A`, `D`, `R`).
#[tauri::command]
pub async fn get_git_status(path: String) -> Result<HashMap<String, String>, String> {
    let repo_path = Path::new(&path);
    if !repo_path.exists() || !repo_path.is_dir() {
        return Err(format!("Directory does not exist: {path}"));
    }

    let output = Command::new("git")
        .args(["status", "--porcelain", "-uall"])
        .current_dir(repo_path)
        .output();

    let output = match output {
        Ok(out) if out.status.success() => out,
        _ => return Ok(HashMap::new()),
    };

    let mut statuses = HashMap::new();
    let stdout = String::from_utf8_lossy(&output.stdout);

    for line in stdout.lines() {
        if line.len() < 4 {
            continue;
        }
        let code = &line[..2];
        let raw_path = line[3..].trim();
        let file_path = if let Some((_, new_path)) = raw_path.split_once(" -> ") {
            new_path
        } else {
            raw_path
        };
        let normalized = file_path.trim_matches('"').replace('\\', "/");

        let badge = if code.contains('?') {
            "U"
        } else if code.contains('A') {
            "A"
        } else if code.contains('D') {
            "D"
        } else if code.contains('R') {
            "R"
        } else {
            "M"
        };

        statuses.insert(normalized, badge.to_string());
    }

    Ok(statuses)
}

/// Reads a file's content and its current `git diff` (if any) for quick preview.
#[tauri::command]
pub async fn read_file_content(
    repo_path: String,
    relative_path: String,
) -> Result<FilePreviewData, String> {
    let root = Path::new(&repo_path);
    if !root.exists() || !root.is_dir() {
        return Err(format!("Repository directory does not exist: {repo_path}"));
    }

    let rel = Path::new(&relative_path);
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
    {
        return Err("Invalid relative file path".to_string());
    }

    let full_path = root.join(rel);
    let mut content = String::new();
    let mut is_binary = false;
    let mut truncated = false;

    if full_path.exists() && full_path.is_file() {
        let bytes = fs::read(&full_path).map_err(|e| format!("Failed to read file: {e}"))?;
        let slice = if bytes.len() > MAX_PREVIEW_BYTES {
            truncated = true;
            &bytes[..MAX_PREVIEW_BYTES]
        } else {
            &bytes[..]
        };

        // Simple binary heuristic: null byte in the inspected prefix.
        if slice.contains(&0) {
            is_binary = true;
        } else {
            content = String::from_utf8_lossy(slice).into_owned();
        }
    }

    let diff_output = Command::new("git")
        .args(["diff", "HEAD", "--", &relative_path])
        .current_dir(root)
        .output();

    let mut diff = match diff_output {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).into_owned(),
        _ => String::new(),
    };

    // Fallback for repos without an initial commit (no HEAD yet).
    if diff.is_empty() {
        if let Ok(out) = Command::new("git")
            .args(["diff", "--", &relative_path])
            .current_dir(root)
            .output()
        {
            if out.status.success() {
                diff = String::from_utf8_lossy(&out.stdout).into_owned();
            }
        }
    }

    Ok(FilePreviewData {
        content,
        diff,
        is_binary,
        truncated,
    })
}

fn slugify_task(input: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;

    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }

    let trimmed = slug.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "agent".to_string()
    } else {
        trimmed.chars().take(32).collect()
    }
}

fn ensure_vex_excluded(repo_root: &Path) {
    let exclude_path = repo_root.join(".git").join("info").join("exclude");
    if !exclude_path.exists() {
        return;
    }

    if let Ok(existing) = fs::read_to_string(&exclude_path) {
        if existing.lines().any(|line| line.trim() == ".vex/" || line.trim() == ".vex") {
            return;
        }
        let mut updated = existing;
        if !updated.ends_with('\n') && !updated.is_empty() {
            updated.push('\n');
        }
        updated.push_str(".vex/\n");
        let _ = fs::write(&exclude_path, updated);
    }
}

/// Creates an isolated `git worktree` under `.vex/worktrees/<session_id>` with branch `vex/<task-slug>`.
#[tauri::command]
pub async fn create_git_worktree(
    repo_path: String,
    session_id: String,
    task_name: String,
) -> Result<WorktreeInfo, String> {
    let root = Path::new(&repo_path);
    if !root.exists() || !root.is_dir() {
        return Err(format!("Repository directory does not exist: {repo_path}"));
    }

    ensure_vex_excluded(root);

    let worktrees_dir = root.join(".vex").join("worktrees");
    fs::create_dir_all(&worktrees_dir)
        .map_err(|e| format!("Failed to create worktrees directory: {e}"))?;

    let worktree_path: PathBuf = worktrees_dir.join(&session_id);
    let short_id: String = session_id.chars().take(6).collect();
    let base_slug = slugify_task(&task_name);
    let branch_name = format!("vex/{base_slug}-{short_id}");

    let worktree_str = worktree_path.to_string_lossy().to_string();
    let output = Command::new("git")
        .args(["worktree", "add", &worktree_str, "-b", &branch_name])
        .current_dir(root)
        .output()
        .map_err(|e| format!("Failed to execute git worktree add: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "git worktree add failed".to_string()
        } else {
            stderr
        });
    }

    Ok(WorktreeInfo {
        worktree_path: worktree_str,
        branch_name,
    })
}

/// Removes an agent's `git worktree` and optionally prunes/deletes its branch.
#[tauri::command]
pub async fn remove_git_worktree(
    repo_path: String,
    worktree_path: String,
    branch_name: Option<String>,
    delete_branch: Option<bool>,
) -> Result<(), String> {
    let root = Path::new(&repo_path);
    if !root.exists() || !root.is_dir() {
        return Err(format!("Repository directory does not exist: {repo_path}"));
    }

    let output = Command::new("git")
        .args(["worktree", "remove", "--force", &worktree_path])
        .current_dir(root)
        .output()
        .map_err(|e| format!("Failed to execute git worktree remove: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "git worktree remove failed".to_string()
        } else {
            stderr
        });
    }

    if delete_branch.unwrap_or(false) {
        if let Some(branch) = branch_name.filter(|b| !b.trim().is_empty()) {
            let _ = Command::new("git")
                .args(["branch", "-D", &branch])
                .current_dir(root)
                .output();
        }
    }

    Ok(())
}

/// Sends a native OS desktop notification (used when a background agent waits for input).
#[tauri::command]
pub async fn send_native_notification(title: String, body: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!(
            "display notification \"{}\" with title \"{}\"",
            esc(&body),
            esc(&title)
        );
        let _ = Command::new("osascript").args(["-e", &script]).output();
    }

    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("notify-send").args([&title, &body]).output();
    }

    #[cfg(target_os = "windows")]
    {
        let _ = (&title, &body);
    }

    Ok(())
}

/// Lists Vex-managed git worktrees under `.vex/worktrees/` via `git worktree list --porcelain`.
#[tauri::command]
pub async fn list_git_worktrees(repo_path: String) -> Result<Vec<WorktreeInfo>, String> {
    let root = Path::new(&repo_path);
    if !root.exists() || !root.is_dir() {
        return Err(format!("Repository directory does not exist: {repo_path}"));
    }

    let output = Command::new("git")
        .args(["worktree", "list", "--porcelain"])
        .current_dir(root)
        .output();

    let output = match output {
        Ok(out) if out.status.success() => out,
        _ => return Ok(Vec::new()),
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_vex_worktrees(&stdout))
}

fn parse_vex_worktrees(porcelain: &str) -> Vec<WorktreeInfo> {
    let mut results = Vec::new();
    let mut current_path: Option<String> = None;
    let mut current_branch = String::new();

    for line in porcelain.lines().chain(std::iter::once("")) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if let Some(path) = current_path.take() {
                if path.contains(".vex/worktrees") || path.contains(".vex\\worktrees") {
                    results.push(WorktreeInfo {
                        worktree_path: path,
                        branch_name: std::mem::take(&mut current_branch),
                    });
                }
            }
            current_branch.clear();
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("worktree ") {
            current_path = Some(rest.trim().to_string());
        } else if let Some(rest) = trimmed.strip_prefix("branch ") {
            let short = rest.trim().strip_prefix("refs/heads/").unwrap_or(rest.trim());
            current_branch = short.to_string();
        }
    }

    results
}

fn parse_shortstat(line: &str) -> GitDiffStats {
    let mut stats = GitDiffStats {
        files_changed: 0,
        insertions: 0,
        deletions: 0,
    };

    for part in line.split(',') {
        let trimmed = part.trim();
        let num = trimmed
            .split_whitespace()
            .next()
            .and_then(|n| n.parse::<u64>().ok())
            .unwrap_or(0);
        if trimmed.contains("file") {
            stats.files_changed = num;
        } else if trimmed.contains("insertion") {
            stats.insertions = num;
        } else if trimmed.contains("deletion") {
            stats.deletions = num;
        }
    }

    stats
}

/// Returns a lightweight diff summary (`filesChanged`, `insertions`, `deletions`) for `cwd`.
#[tauri::command]
pub async fn get_git_diff_stats(cwd: String) -> Result<GitDiffStats, String> {
    let root = Path::new(&cwd);
    if !root.exists() || !root.is_dir() {
        return Ok(GitDiffStats {
            files_changed: 0,
            insertions: 0,
            deletions: 0,
        });
    }

    let output = Command::new("git")
        .args(["diff", "--shortstat", "HEAD"])
        .current_dir(root)
        .output();

    let stdout = match output {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).into_owned(),
        _ => match Command::new("git")
            .args(["diff", "--shortstat"])
            .current_dir(root)
            .output()
        {
            Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).into_owned(),
            _ => String::new(),
        },
    };

    let mut stats = parse_shortstat(&stdout);

    // Include untracked files in `files_changed` count.
    if let Ok(status_out) = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(root)
        .output()
    {
        if status_out.status.success() {
            let untracked = String::from_utf8_lossy(&status_out.stdout)
                .lines()
                .filter(|l| l.starts_with("??"))
                .count() as u64;
            stats.files_changed += untracked;
        }
    }

    Ok(stats)
}

/// Merges a worktree branch into the main repository's current branch, aborting cleanly on conflicts.
#[tauri::command]
pub async fn merge_worktree_branch(
    repo_path: String,
    branch_name: String,
) -> Result<(), String> {
    let root = Path::new(&repo_path);
    if !root.exists() || !root.is_dir() {
        return Err(format!("Repository directory does not exist: {repo_path}"));
    }

    let msg = format!("Merge {branch_name} from Vex worktree");
    let output = Command::new("git")
        .args(["merge", "--no-ff", &branch_name, "-m", &msg])
        .current_dir(root)
        .output()
        .map_err(|e| format!("Failed to execute git merge: {e}"))?;

    if !output.status.success() {
        let _ = Command::new("git")
            .args(["merge", "--abort"])
            .current_dir(root)
            .output();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return Err(if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            "Git merge failed (conflicts or uncommitted changes)".to_string()
        });
    }

    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RealProviderWindow {
    pub provider: String,
    pub tokens_used: u64,
    pub cache_read_tokens: u64,
    pub requests_count: u64,
    pub window_start_ms: Option<u64>,
    pub resets_at_ms: Option<u64>,
    pub source: String,
}

#[derive(Deserialize)]
struct ClaudeJsonlLine {
    timestamp: Option<String>,
    #[serde(rename = "requestId")]
    request_id: Option<String>,
    message: Option<ClaudeMessage>,
}

#[derive(Deserialize)]
struct ClaudeMessage {
    usage: Option<ClaudeUsage>,
}

#[derive(Deserialize)]
struct ClaudeUsage {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
}

const FIVE_HOURS_MS: u64 = 5 * 3600 * 1000;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_millis() as u64
}

/// Converts a civil date (Howard Hinnant's algorithm) to days since 1970-01-01.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Parses an ISO-8601 UTC timestamp like `2026-12-01T16:10:05.123Z` into epoch milliseconds.
fn parse_iso8601_utc_ms(ts: &str) -> Option<u64> {
    let ts = ts.trim();
    if ts.len() < 19 {
        return None;
    }
    let y: i64 = ts.get(0..4)?.parse().ok()?;
    let m: i64 = ts.get(5..7)?.parse().ok()?;
    let d: i64 = ts.get(8..10)?.parse().ok()?;
    let hh: i64 = ts.get(11..13)?.parse().ok()?;
    let mm: i64 = ts.get(14..16)?.parse().ok()?;
    let ss: i64 = ts.get(17..19)?.parse().ok()?;

    let days = days_from_civil(y, m, d);
    let total_secs = days * 86_400 + hh * 3600 + mm * 60 + ss;
    if total_secs < 0 {
        return None;
    }
    Some((total_secs as u64) * 1000)
}

fn collect_recent_jsonl_files(dir: &Path, cutoff: SystemTime, out: &mut Vec<PathBuf>) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_recent_jsonl_files(&path, cutoff, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if modified >= cutoff {
                        out.push(path);
                    }
                }
            }
        }
    }
}

fn read_claude_5h_usage(home: &Path, now: u64) -> RealProviderWindow {
    let projects_dir = home.join(".claude").join("projects");
    if !projects_dir.exists() {
        return RealProviderWindow {
            provider: "claude".to_string(),
            tokens_used: 0,
            cache_read_tokens: 0,
            requests_count: 0,
            window_start_ms: None,
            resets_at_ms: None,
            source: "none".to_string(),
        };
    }

    let window_cutoff_ms = now.saturating_sub(FIVE_HOURS_MS);
    let file_cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(6 * 3600))
        .unwrap_or(UNIX_EPOCH);

    let mut files = Vec::new();
    collect_recent_jsonl_files(&projects_dir, file_cutoff, &mut files);

    let mut seen_requests = HashSet::new();
    let mut tokens_used = 0u64;
    let mut cache_read_tokens = 0u64;
    let mut requests_count = 0u64;
    let mut min_ts: Option<u64> = None;

    for file_path in files {
        let file = match File::open(&file_path) {
            Ok(f) => f,
            Err(_) => continue,
        };
        let reader = BufReader::new(file);
        for line in reader.lines().map_while(Result::ok) {
            if !line.contains("\"usage\"") {
                continue;
            }
            let parsed: ClaudeJsonlLine = match serde_json::from_str(&line) {
                Ok(p) => p,
                Err(_) => continue,
            };
            let ts_ms = match parsed.timestamp.as_deref().and_then(parse_iso8601_utc_ms) {
                Some(t) if t >= window_cutoff_ms && t <= now + 60_000 => t,
                _ => continue,
            };
            let usage = match parsed.message.and_then(|m| m.usage) {
                Some(u) => u,
                None => continue,
            };

            if let Some(req_id) = parsed.request_id {
                if !seen_requests.insert(req_id) {
                    continue;
                }
            }

            let input = usage.input_tokens.unwrap_or(0);
            let output = usage.output_tokens.unwrap_or(0);
            let cache_create = usage.cache_creation_input_tokens.unwrap_or(0);
            let cache_read = usage.cache_read_input_tokens.unwrap_or(0);

            tokens_used += input + output + cache_create;
            cache_read_tokens += cache_read;
            requests_count += 1;
            min_ts = Some(match min_ts {
                Some(prev) => prev.min(ts_ms),
                None => ts_ms,
            });
        }
    }

    RealProviderWindow {
        provider: "claude".to_string(),
        tokens_used,
        cache_read_tokens,
        requests_count,
        window_start_ms: min_ts,
        resets_at_ms: min_ts.map(|t| t + FIVE_HOURS_MS),
        source: "local_logs".to_string(),
    }
}

fn read_dir_activity_5h(provider: &str, dir: &Path, now: u64) -> RealProviderWindow {
    if !dir.exists() {
        return RealProviderWindow {
            provider: provider.to_string(),
            tokens_used: 0,
            cache_read_tokens: 0,
            requests_count: 0,
            window_start_ms: None,
            resets_at_ms: None,
            source: "none".to_string(),
        };
    }

    let window_cutoff_ms = now.saturating_sub(FIVE_HOURS_MS);
    let mut requests_count = 0u64;
    let mut min_ts: Option<u64> = None;

    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if let Ok(dur) = modified.duration_since(UNIX_EPOCH) {
                        let ts_ms = dur.as_millis() as u64;
                        if ts_ms >= window_cutoff_ms && ts_ms <= now + 60_000 {
                            requests_count += 1;
                            min_ts = Some(match min_ts {
                                Some(prev) => prev.min(ts_ms),
                                None => ts_ms,
                            });
                        }
                    }
                }
            }
        }
    }

    RealProviderWindow {
        provider: provider.to_string(),
        tokens_used: 0,
        cache_read_tokens: 0,
        requests_count,
        window_start_ms: min_ts,
        resets_at_ms: min_ts.map(|t| t + FIVE_HOURS_MS),
        source: "local_logs".to_string(),
    }
}

/// Reads local CLI session logs (`~/.claude/projects`, `~/.gemini/antigravity-cli`, etc.)
/// to compute real 5-hour sliding window usage and reset timestamps.
#[tauri::command]
pub async fn get_provider_real_usage() -> Result<Vec<RealProviderWindow>, String> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .ok_or_else(|| "Could not resolve home directory".to_string())?;

    let now = now_ms();
    let claude = read_claude_5h_usage(&home, now);
    let agy_dir = home.join(".gemini").join("antigravity-cli").join("conversations");
    let agy = read_dir_activity_5h("agy", &agy_dir, now);
    let gemini_dir = home.join(".gemini").join("tmp");
    let gemini = read_dir_activity_5h("gemini", &gemini_dir, now);

    Ok(vec![claude, agy, gemini])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_task_sanitizes_and_falls_back() {
        assert_eq!(slugify_task("Auth Refactor #2"), "auth-refactor-2");
        assert_eq!(slugify_task("   ---   "), "agent");
    }

    #[test]
    fn parse_shortstat_extracts_counts() {
        let s = parse_shortstat(" 3 files changed, 42 insertions(+), 7 deletions(-)");
        assert_eq!(s.files_changed, 3);
        assert_eq!(s.insertions, 42);
        assert_eq!(s.deletions, 7);
    }

    #[test]
    fn parse_vex_worktrees_filters_only_vex_managed_entries() {
        let porcelain = "\
worktree /Users/dev/app
HEAD abc123
branch refs/heads/main

worktree /Users/dev/app/.vex/worktrees/sess-1
HEAD def456
branch refs/heads/vex/auth-sess-1
";
        let items = parse_vex_worktrees(porcelain);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].worktree_path, "/Users/dev/app/.vex/worktrees/sess-1");
        assert_eq!(items[0].branch_name, "vex/auth-sess-1");
    }

    #[test]
    fn parse_iso8601_utc_ms_parses_known_timestamp() {
        // 1970-01-01T00:01:00.000Z == 60_000 ms
        assert_eq!(parse_iso8601_utc_ms("1970-01-01T00:01:00.000Z"), Some(60_000));
        assert!(parse_iso8601_utc_ms("2026-12-01T16:10:05.123Z").is_some());
        assert_eq!(parse_iso8601_utc_ms("invalid"), None);
    }

    #[tokio::test]
    async fn read_file_content_blocks_path_traversal() {
        let err = read_file_content(".".to_string(), "../Cargo.toml".to_string())
            .await
            .expect_err("path traversal must fail");
        assert!(err.contains("Invalid relative file path"));
    }
}
