use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeInfo {
    pub worktree_path: String,
    pub branch_name: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GitDiffStats {
    pub files_changed: u64,
    pub insertions: u64,
    pub deletions: u64,
}

/// Resolves the current Git branch name for a repository path, if available.
pub fn get_git_branch(path: &str) -> Result<String, String> {
    let repo_path = Path::new(path);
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

/// Parses `git status --porcelain` into a map of relative path -> single-letter status (`M`, `U`, `A`, `D`, `R`).
pub fn get_git_status(path: &str) -> Result<HashMap<String, String>, String> {
    let repo_path = Path::new(path);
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

pub fn slugify_task(input: &str) -> String {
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
        if existing
            .lines()
            .any(|line| line.trim() == ".vex/" || line.trim() == ".vex")
        {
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

/// Creates an isolated `git worktree` under `.vex/worktrees/<session_id>` with branch `vex/<task-slug>-<id>`.
pub fn create_git_worktree(
    repo_path: &str,
    session_id: &str,
    task_name: &str,
) -> Result<WorktreeInfo, String> {
    let root = Path::new(repo_path);
    if !root.exists() || !root.is_dir() {
        return Err(format!("Repository directory does not exist: {repo_path}"));
    }

    ensure_vex_excluded(root);

    let worktrees_dir = root.join(".vex").join("worktrees");
    fs::create_dir_all(&worktrees_dir)
        .map_err(|e| format!("Failed to create worktrees directory: {e}"))?;

    let worktree_path: PathBuf = worktrees_dir.join(session_id);
    let short_id: String = session_id.chars().take(6).collect();
    let base_slug = slugify_task(task_name);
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

/// Removes an agent's `git worktree` and optionally deletes its branch.
pub fn remove_git_worktree(
    repo_path: &str,
    worktree_path: &str,
    branch_name: Option<&str>,
    delete_branch: bool,
) -> Result<(), String> {
    let root = Path::new(repo_path);
    if !root.exists() || !root.is_dir() {
        return Err(format!("Repository directory does not exist: {repo_path}"));
    }

    let output = Command::new("git")
        .args(["worktree", "remove", "--force", worktree_path])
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

    if delete_branch {
        if let Some(branch) = branch_name.filter(|b| !b.trim().is_empty()) {
            let _ = Command::new("git")
                .args(["branch", "-D", branch])
                .current_dir(root)
                .output();
        }
    }

    Ok(())
}

/// Lists Vex-managed git worktrees under `.vex/worktrees/` via `git worktree list --porcelain`.
pub fn list_git_worktrees(repo_path: &str) -> Result<Vec<WorktreeInfo>, String> {
    let root = Path::new(repo_path);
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

pub fn parse_vex_worktrees(porcelain: &str) -> Vec<WorktreeInfo> {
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

pub fn parse_shortstat(line: &str) -> GitDiffStats {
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

/// Returns a lightweight diff summary (`files_changed`, `insertions`, `deletions`) for `cwd`.
pub fn get_git_diff_stats(cwd: &str) -> GitDiffStats {
    let root = Path::new(cwd);
    if !root.exists() || !root.is_dir() {
        return GitDiffStats {
            files_changed: 0,
            insertions: 0,
            deletions: 0,
        };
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

    stats
}

/// Merges a worktree branch into the main repository's current branch, aborting cleanly on conflicts.
pub fn merge_worktree_branch(repo_path: &str, branch_name: &str) -> Result<(), String> {
    let root = Path::new(repo_path);
    if !root.exists() || !root.is_dir() {
        return Err(format!("Repository directory does not exist: {repo_path}"));
    }

    let msg = format!("Merge {branch_name} from Vex worktree");
    let output = Command::new("git")
        .args(["merge", "--no-ff", branch_name, "-m", &msg])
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
        assert_eq!(
            items[0].worktree_path,
            "/Users/dev/app/.vex/worktrees/sess-1"
        );
        assert_eq!(items[0].branch_name, "vex/auth-sess-1");
    }
}
