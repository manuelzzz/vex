import { invoke } from "@tauri-apps/api/core";

export interface FileTreeNode {
  name: string;
  path: string;
  isDir: boolean;
  children?: FileTreeNode[];
}

export interface FilePreviewData {
  content: string;
  diff: string;
  isBinary: boolean;
  truncated: boolean;
}

export interface WorktreeInfo {
  worktreePath: string;
  branchName: string;
}

export interface GitDiffStats {
  filesChanged: number;
  insertions: number;
  deletions: number;
}

export interface RealProviderWindow {
  provider: string;
  tokensUsed: number;
  cacheReadTokens: number;
  requestsCount: number;
  windowStartMs?: number | null;
  resetsAtMs?: number | null;
  source: string;
}

export type PtyRuntimeStatus = "running" | "waiting_input" | "idle";

export interface PtyQuotaPayload {
  hitLimit: boolean;
  resetsAtMs?: number;
}

/**
 * Centralized, strongly-typed Tauri v2 IPC client matching docs/IPC_CONTRACT.md.
 */
export const ipc = {
  spawnAgentSession(params: {
    sessionId: string;
    cwd: string;
    shellCmd?: string | null;
  }): Promise<void> {
    return invoke<void>("spawn_agent_session", params);
  },

  writeToSession(params: { sessionId: string; data: string }): Promise<void> {
    return invoke<void>("write_to_session", params);
  },

  resizeSession(params: {
    sessionId: string;
    rows: number;
    cols: number;
  }): Promise<void> {
    return invoke<void>("resize_session", params);
  },

  killSession(params: { sessionId: string }): Promise<void> {
    return invoke<void>("kill_session", params);
  },

  getGitBranch(params: { path: string }): Promise<string> {
    return invoke<string>("get_git_branch", params);
  },

  getRepoTree(params: { path: string }): Promise<FileTreeNode[]> {
    return invoke<FileTreeNode[]>("get_repo_tree", params);
  },

  getGitStatus(params: { path: string }): Promise<Record<string, string>> {
    return invoke<Record<string, string>>("get_git_status", params);
  },

  readFileContent(params: {
    repoPath: string;
    relativePath: string;
  }): Promise<FilePreviewData> {
    return invoke<FilePreviewData>("read_file_content", params);
  },

  createGitWorktree(params: {
    repoPath: string;
    sessionId: string;
    taskName: string;
  }): Promise<WorktreeInfo> {
    return invoke<WorktreeInfo>("create_git_worktree", params);
  },

  removeGitWorktree(params: {
    repoPath: string;
    worktreePath: string;
    branchName?: string | null;
    deleteBranch?: boolean;
  }): Promise<void> {
    return invoke<void>("remove_git_worktree", params);
  },

  listGitWorktrees(params: { repoPath: string }): Promise<WorktreeInfo[]> {
    return invoke<WorktreeInfo[]>("list_git_worktrees", params);
  },

  getGitDiffStats(params: { cwd: string }): Promise<GitDiffStats> {
    return invoke<GitDiffStats>("get_git_diff_stats", params);
  },

  mergeWorktreeBranch(params: {
    repoPath: string;
    branchName: string;
  }): Promise<void> {
    return invoke<void>("merge_worktree_branch", params);
  },

  getProviderRealUsage(): Promise<RealProviderWindow[]> {
    return invoke<RealProviderWindow[]>("get_provider_real_usage");
  },

  sendNativeNotification(params: {
    title: string;
    body: string;
  }): Promise<void> {
    return invoke<void>("send_native_notification", params);
  },
};
