import { create } from "zustand";
import { createJSONStorage, persist } from "zustand/middleware";
import { ipc } from "../lib/ipc";

export interface Repository {
  id: string;
  name: string;
  path: string;
  branch: string;
}

export type AgentStatus =
  | "starting"
  | "running"
  | "waiting_input"
  | "idle"
  | "exited"
  | "error";

export type GridLayout = "focus" | "split" | "grid";

export type ProviderId = "claude" | "gemini" | "agy" | "aider" | "custom";

export interface ProviderUsageEntry {
  sessions: number;
  activeSeconds: number;
  quotaLimit: number;
  tokenBudget5h?: number;
  hitLimitUntilMs?: number;
}

export type ProviderUsageMap = Record<ProviderId, ProviderUsageEntry>;

export const DEFAULT_PROVIDER_USAGE: ProviderUsageMap = {
  claude: { sessions: 0, activeSeconds: 0, quotaLimit: 50, tokenBudget5h: 500_000 },
  gemini: { sessions: 0, activeSeconds: 0, quotaLimit: 50 },
  agy: { sessions: 0, activeSeconds: 0, quotaLimit: 50 },
  aider: { sessions: 0, activeSeconds: 0, quotaLimit: 50 },
  custom: { sessions: 0, activeSeconds: 0, quotaLimit: 50 },
};

export function inferProviderFromCmd(shellCmd?: string): ProviderId | null {
  const cmd = (shellCmd ?? "").trim().toLowerCase();
  if (!cmd) return null;
  if (cmd.startsWith("claude")) return "claude";
  if (cmd.startsWith("gemini")) return "gemini";
  if (cmd.startsWith("agy")) return "agy";
  if (cmd.startsWith("aider")) return "aider";
  return "custom";
}

export interface AgentSession {
  sessionId: string;
  name: string;
  repoId: string;
  repoName: string;
  cwd: string;
  shellCmd: string;
  provider?: ProviderId | "shell";
  initialPrompt?: string;
  worktreePath?: string;
  worktreeBranch?: string;
  status: AgentStatus;
  errorMessage?: string;
  createdAt: number;
}

export interface PromptSnippet {
  id: string;
  title: string;
  prompt: string;
}

export interface ToastItem {
  id: string;
  type: "info" | "success" | "error";
  message: string;
}

export interface RecentSpawn {
  id: string;
  name: string;
  repoId: string;
  shellCmd: string;
  provider: ProviderId | "shell";
  initialPrompt?: string;
  isolateWorktree: boolean;
}

export interface TeamTemplateMember {
  name: string;
  shellCmd: string;
  provider: ProviderId | "shell";
  isolateWorktree: boolean;
  initialPrompt?: string;
}

export interface TeamTemplate {
  id: string;
  title: string;
  members: TeamTemplateMember[];
}

const DEFAULT_TEAM_TEMPLATES: TeamTemplate[] = [
  {
    id: "team-code-review",
    title: "Code + Review",
    members: [
      {
        name: "Implementer",
        shellCmd: "claude",
        provider: "claude",
        isolateWorktree: true,
      },
      {
        name: "Reviewer",
        shellCmd: "gemini",
        provider: "gemini",
        isolateWorktree: false,
      },
    ],
  },
  {
    id: "team-fullstack-trio",
    title: "Fullstack Trio",
    members: [
      {
        name: "Architect",
        shellCmd: "claude",
        provider: "claude",
        isolateWorktree: true,
      },
      {
        name: "Builder",
        shellCmd: "agy",
        provider: "agy",
        isolateWorktree: true,
      },
      {
        name: "Test Runner",
        shellCmd: "",
        provider: "shell",
        isolateWorktree: false,
      },
    ],
  },
];

const DEFAULT_SNIPPETS: PromptSnippet[] = [
  {
    id: "preset-review-diff",
    title: "Revisar git diff atual",
    prompt:
      "Review the current git diff in this repository, identify any bugs, edge cases, or code quality issues, and summarize your findings.",
  },
  {
    id: "preset-unit-tests",
    title: "Criar testes unitários",
    prompt:
      "Write comprehensive unit tests for the recent changes or core modules in this repository and run the test suite to verify they pass.",
  },
  {
    id: "preset-explain-arch",
    title: "Explicar arquitetura deste repo",
    prompt:
      "Explore the codebase structure and provide a concise architectural overview, including key modules, data flow, and entry points.",
  },
  {
    id: "preset-fix-build",
    title: "Corrigir erros de build/lint",
    prompt:
      "Run the build, typecheck, and lint commands for this project, diagnose any errors or warnings, and fix them cleanly.",
  },
];

interface VexState {
  repos: Repository[];
  selectedRepoId: string | null;
  gridLayout: GridLayout;
  isSidebarOpen: boolean;
  terminalFontSize: number;
  snippets: PromptSnippet[];
  providerUsage: ProviderUsageMap;
  recentSpawns: RecentSpawn[];
  teamTemplates: TeamTemplate[];
  agents: AgentSession[];
  toasts: ToastItem[];
  focusedAgentId: string | null;
  maximizedAgentId: string | null;

  addRepo: (path: string, customName?: string) => Promise<Repository>;
  removeRepo: (repoId: string) => void;
  refreshRepoBranch: (repoId: string) => Promise<void>;
  selectRepo: (repoId: string | null) => void;
  setGridLayout: (layout: GridLayout) => void;
  toggleSidebar: () => void;
  adjustTerminalFontSize: (delta: number) => void;
  resetTerminalFontSize: () => void;

  addSnippet: (title: string, prompt: string) => void;
  updateSnippet: (id: string, title: string, prompt: string) => void;
  deleteSnippet: (id: string) => void;

  addTeamTemplate: (title: string, members: TeamTemplateMember[]) => void;
  deleteTeamTemplate: (id: string) => void;

  tickActiveProviderUsage: (seconds: number) => void;
  setProviderQuotaLimit: (provider: ProviderId, quotaLimit: number) => void;
  setProviderTokenBudget: (provider: ProviderId, tokenBudget5h: number) => void;
  setProviderQuotaHit: (provider: ProviderId, resetsAtMs?: number) => void;
  resetProviderUsage: () => void;

  spawnAgent: (params: {
    sessionId?: string;
    name: string;
    repoId: string;
    cwd?: string;
    shellCmd?: string;
    provider?: ProviderId | "shell";
    initialPrompt?: string;
    worktreePath?: string;
    worktreeBranch?: string;
  }) => AgentSession | null;
  setAgentStatus: (
    sessionId: string,
    status: AgentStatus,
    errorMessage?: string
  ) => void;
  killAgent: (
    sessionId: string,
    options?: {
      removeWorktree?: boolean;
      deleteBranch?: boolean;
      mergeWorktree?: boolean;
    }
  ) => Promise<void>;
  setFocusedAgent: (sessionId: string | null) => void;
  toggleMaximizeAgent: (sessionId: string) => void;
  notify: (type: ToastItem["type"], message: string) => void;
  dismissToast: (id: string) => void;
}

function basename(path: string): string {
  const normalized = path.replace(/[\\/]+$/, "");
  const parts = normalized.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export const useVexStore = create<VexState>()(
  persist(
    (set, get) => ({
      repos: [],
      selectedRepoId: null,
      gridLayout: "split",
      isSidebarOpen: true,
      terminalFontSize: 12.5,
      snippets: DEFAULT_SNIPPETS,
      providerUsage: DEFAULT_PROVIDER_USAGE,
      recentSpawns: [],
      teamTemplates: DEFAULT_TEAM_TEMPLATES,
      agents: [],
      toasts: [],
      focusedAgentId: null,
      maximizedAgentId: null,

      addRepo: async (path, customName) => {
        const trimmedPath = path.trim();
        const existing = get().repos.find((r) => r.path === trimmedPath);
        if (existing) {
          return existing;
        }

        let branch: string;
        try {
          branch = await ipc.getGitBranch({
            path: trimmedPath,
          });
        } catch {
          branch = "unknown";
        }

        const repo: Repository = {
          id: crypto.randomUUID(),
          name: customName?.trim() || basename(trimmedPath),
          path: trimmedPath,
          branch,
        };

        set((state) => ({
          repos: [...state.repos, repo],
        }));

        return repo;
      },

      removeRepo: (repoId) => {
        set((state) => ({
          repos: state.repos.filter((r) => r.id !== repoId),
          selectedRepoId:
            state.selectedRepoId === repoId ? null : state.selectedRepoId,
        }));
      },

      refreshRepoBranch: async (repoId) => {
        const repo = get().repos.find((r) => r.id === repoId);
        if (!repo) return;
        try {
          const branch = await ipc.getGitBranch({
            path: repo.path,
          });
          set((state) => ({
            repos: state.repos.map((r) =>
              r.id === repoId ? { ...r, branch } : r
            ),
          }));
        } catch {
          // Keep existing branch if git check fails
        }
      },

      selectRepo: (repoId) => {
        set({ selectedRepoId: repoId });
      },

      setGridLayout: (gridLayout) => {
        set({ gridLayout, maximizedAgentId: null });
      },

      toggleSidebar: () => {
        set((state) => ({ isSidebarOpen: !state.isSidebarOpen }));
      },

      adjustTerminalFontSize: (delta) => {
        set((state) => ({
          terminalFontSize: Math.min(
            20,
            Math.max(9, Number((state.terminalFontSize + delta).toFixed(1)))
          ),
        }));
      },

      resetTerminalFontSize: () => {
        set({ terminalFontSize: 12.5 });
      },

      addSnippet: (title, prompt) => {
        const trimmedTitle = title.trim();
        const trimmedPrompt = prompt.trim();
        if (!trimmedTitle || !trimmedPrompt) return;
        set((state) => ({
          snippets: [
            ...state.snippets,
            {
              id: crypto.randomUUID(),
              title: trimmedTitle,
              prompt: trimmedPrompt,
            },
          ],
        }));
      },

      updateSnippet: (id, title, prompt) => {
        const trimmedTitle = title.trim();
        const trimmedPrompt = prompt.trim();
        if (!trimmedTitle || !trimmedPrompt) return;
        set((state) => ({
          snippets: state.snippets.map((s) =>
            s.id === id ? { ...s, title: trimmedTitle, prompt: trimmedPrompt } : s
          ),
        }));
      },

      deleteSnippet: (id) => {
        set((state) => ({
          snippets: state.snippets.filter((s) => s.id !== id),
        }));
      },

      addTeamTemplate: (title, members) => {
        const trimmed = title.trim();
        if (!trimmed || members.length === 0) return;
        set((state) => ({
          teamTemplates: [
            ...state.teamTemplates,
            { id: crypto.randomUUID(), title: trimmed, members },
          ],
        }));
      },

      deleteTeamTemplate: (id) => {
        set((state) => ({
          teamTemplates: state.teamTemplates.filter((t) => t.id !== id),
        }));
      },

      tickActiveProviderUsage: (seconds) => {
        const activeAgents = get().agents.filter(
          (a) => a.status === "running" || a.status === "waiting_input"
        );
        if (activeAgents.length === 0) return;

        set((state) => {
          const next = { ...state.providerUsage };
          let changed = false;
          for (const agent of activeAgents) {
            const p =
              agent.provider && agent.provider !== "shell"
                ? agent.provider
                : inferProviderFromCmd(agent.shellCmd);
            if (!p) continue;
            const current = next[p] ?? {
              sessions: 0,
              activeSeconds: 0,
              quotaLimit: 50,
            };
            next[p] = {
              ...current,
              activeSeconds: current.activeSeconds + seconds,
            };
            changed = true;
          }
          return changed ? { providerUsage: next } : state;
        });
      },

      setProviderQuotaLimit: (provider, quotaLimit) => {
        const clamped = Math.max(1, Math.round(quotaLimit));
        set((state) => ({
          providerUsage: {
            ...state.providerUsage,
            [provider]: {
              ...(state.providerUsage[provider] ?? {
                sessions: 0,
                activeSeconds: 0,
                quotaLimit: 50,
              }),
              quotaLimit: clamped,
            },
          },
        }));
      },

      setProviderTokenBudget: (provider, tokenBudget5h) => {
        const clamped = Math.max(1000, Math.round(tokenBudget5h));
        set((state) => ({
          providerUsage: {
            ...state.providerUsage,
            [provider]: {
              ...(state.providerUsage[provider] ?? {
                sessions: 0,
                activeSeconds: 0,
                quotaLimit: 50,
              }),
              tokenBudget5h: clamped,
            },
          },
        }));
      },

      setProviderQuotaHit: (provider, resetsAtMs) => {
        const fallbackReset = Date.now() + 5 * 3600 * 1000;
        set((state) => ({
          providerUsage: {
            ...state.providerUsage,
            [provider]: {
              ...(state.providerUsage[provider] ?? {
                sessions: 0,
                activeSeconds: 0,
                quotaLimit: 50,
              }),
              hitLimitUntilMs: resetsAtMs ?? fallbackReset,
            },
          },
        }));
      },

      resetProviderUsage: () => {
        set((state) => {
          const next = { ...state.providerUsage };
          (Object.keys(next) as ProviderId[]).forEach((key) => {
            next[key] = {
              ...next[key],
              sessions: 0,
              activeSeconds: 0,
            };
          });
          return { providerUsage: next };
        });
      },

      spawnAgent: ({
        sessionId: providedSessionId,
        name,
        repoId,
        cwd,
        shellCmd,
        provider,
        initialPrompt,
        worktreePath,
        worktreeBranch,
      }) => {
        const repo = get().repos.find((r) => r.id === repoId);
        if (!repo) return null;

        const sessionId = providedSessionId || crypto.randomUUID();
        const agentNumber = get().agents.length + 1;
        const resolvedName = name.trim() || `Agent #${agentNumber}`;
        const resolvedCmd = shellCmd?.trim() || "";
        const resolvedPrompt = initialPrompt?.trim() || undefined;
        const resolvedProvider =
          provider ?? inferProviderFromCmd(resolvedCmd) ?? "shell";

        const session: AgentSession = {
          sessionId,
          name: resolvedName,
          repoId: repo.id,
          repoName: repo.name,
          cwd: cwd || repo.path,
          shellCmd: resolvedCmd,
          provider: resolvedProvider,
          initialPrompt: resolvedPrompt,
          worktreePath,
          worktreeBranch,
          status: "starting",
          createdAt: Date.now(),
        };

        set((state) => {
          const nextUsage = { ...state.providerUsage };
          if (resolvedProvider !== "shell") {
            const cur = nextUsage[resolvedProvider] ?? {
              sessions: 0,
              activeSeconds: 0,
              quotaLimit: 50,
            };
            nextUsage[resolvedProvider] = {
              ...cur,
              sessions: cur.sessions + 1,
            };
          }
          const recentEntry: RecentSpawn = {
            id: crypto.randomUUID(),
            name: resolvedName,
            repoId: repo.id,
            shellCmd: resolvedCmd,
            provider: resolvedProvider,
            initialPrompt: resolvedPrompt,
            isolateWorktree: Boolean(worktreePath),
          };
          const dedupedRecent = state.recentSpawns.filter(
            (r) =>
              !(
                r.repoId === recentEntry.repoId &&
                r.shellCmd === recentEntry.shellCmd &&
                r.name === recentEntry.name
              )
          );
          return {
            agents: [...state.agents, session],
            focusedAgentId: sessionId,
            providerUsage: nextUsage,
            recentSpawns: [recentEntry, ...dedupedRecent].slice(0, 8),
          };
        });

        return session;
      },

      setAgentStatus: (sessionId, status, errorMessage) => {
        set((state) => ({
          agents: state.agents.map((a) =>
            a.sessionId === sessionId ? { ...a, status, errorMessage } : a
          ),
        }));
      },

      killAgent: async (sessionId, options) => {
        const agent = get().agents.find((a) => a.sessionId === sessionId);
        const repo = agent
          ? get().repos.find((r) => r.id === agent.repoId)
          : undefined;

        if (options?.mergeWorktree && agent?.worktreeBranch && repo) {
          try {
            await ipc.mergeWorktreeBranch({
              repoPath: repo.path,
              branchName: agent.worktreeBranch,
            });
            get().notify(
              "success",
              `Merged ${agent.worktreeBranch} into ${repo.branch}`
            );
          } catch (err) {
            const msg = err instanceof Error ? err.message : String(err);
            get().notify(
              "error",
              `Merge failed (worktree kept): ${msg}`
            );
            return;
          }
        }

        try {
          await ipc.killSession({ sessionId });
        } catch {
          // Session may already have exited
        }

        if (options?.removeWorktree && agent?.worktreePath && repo) {
          try {
            await ipc.removeGitWorktree({
              repoPath: repo.path,
              worktreePath: agent.worktreePath,
              branchName: agent.worktreeBranch ?? null,
              deleteBranch: options.deleteBranch ?? false,
            });
            get().notify("success", `Removed worktree for ${agent.name}`);
          } catch (err) {
            const msg = err instanceof Error ? err.message : String(err);
            get().notify("error", `Worktree cleanup failed: ${msg}`);
          }
        }

        set((state) => ({
          agents: state.agents.filter((a) => a.sessionId !== sessionId),
          focusedAgentId:
            state.focusedAgentId === sessionId ? null : state.focusedAgentId,
          maximizedAgentId:
            state.maximizedAgentId === sessionId
              ? null
              : state.maximizedAgentId,
        }));
      },

      setFocusedAgent: (sessionId) => {
        set({ focusedAgentId: sessionId });
      },

      toggleMaximizeAgent: (sessionId) => {
        set((state) => ({
          maximizedAgentId:
            state.maximizedAgentId === sessionId ? null : sessionId,
          focusedAgentId: sessionId,
        }));
      },

      notify: (type, message) => {
        const id = crypto.randomUUID();
        set((state) => ({
          toasts: [...state.toasts.slice(-3), { id, type, message }],
        }));
        if (typeof window !== "undefined") {
          window.setTimeout(() => {
            get().dismissToast(id);
          }, 4500);
        }
      },

      dismissToast: (id) => {
        set((state) => ({
          toasts: state.toasts.filter((t) => t.id !== id),
        }));
      },
    }),
    {
      name: "vex.store.v1",
      storage: createJSONStorage(() => localStorage),
      partialize: (state) => ({
        repos: state.repos,
        selectedRepoId: state.selectedRepoId,
        gridLayout: state.gridLayout,
        isSidebarOpen: state.isSidebarOpen,
        terminalFontSize: state.terminalFontSize,
        snippets: state.snippets,
        providerUsage: state.providerUsage,
        recentSpawns: state.recentSpawns,
        teamTemplates: state.teamTemplates,
      }),
    }
  )
);
