use serde::Serialize;
use std::fs;
use std::path::{Component, Path};
use std::process::Command;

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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileTreeNode {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub children: Option<Vec<FileTreeNode>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilePreviewData {
    pub content: String,
    pub diff: String,
    pub is_binary: bool,
    pub truncated: bool,
}

/// Returns the hierarchical file tree for a repository, ignoring heavy build/vendor folders.
pub fn get_repo_tree(path: &str) -> Result<Vec<FileTreeNode>, String> {
    let root = Path::new(path);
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

/// Reads a file's content and its current `git diff` (if any) for quick preview.
pub fn read_file_content(repo_path: &str, relative_path: &str) -> Result<FilePreviewData, String> {
    let root = Path::new(repo_path);
    if !root.exists() || !root.is_dir() {
        return Err(format!("Repository directory does not exist: {repo_path}"));
    }

    let rel = Path::new(relative_path);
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

        if slice.contains(&0) {
            is_binary = true;
        } else {
            content = String::from_utf8_lossy(slice).into_owned();
        }
    }

    let diff_output = Command::new("git")
        .args(["diff", "HEAD", "--", relative_path])
        .current_dir(root)
        .output();

    let mut diff = match diff_output {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).into_owned(),
        _ => String::new(),
    };

    if diff.is_empty() {
        if let Ok(out) = Command::new("git")
            .args(["diff", "--", relative_path])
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_file_content_blocks_path_traversal() {
        let err = read_file_content(".", "../Cargo.toml").expect_err("path traversal must fail");
        assert!(err.contains("Invalid relative file path"));
    }
}
