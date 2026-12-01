import { useCallback, useEffect, useMemo, useState } from "react";
import { Plus, TerminalSquare, FolderPlus, GitBranch, Trash2, X } from "lucide-react";
import { ipc, WorktreeInfo } from "./lib/ipc";
import { AgentCard } from "./components/AgentCard";
import { AddRepoModal } from "./components/AddRepoModal";
import { CloseAgentModal } from "./components/CloseAgentModal";
import { CommandPaletteModal } from "./components/CommandPaletteModal";
import { FilePreviewPane } from "./components/FilePreviewPane";
import { Header } from "./components/Header";
import { ShortcutsModal } from "./components/ShortcutsModal";
import { Sidebar } from "./components/Sidebar";
import { SpawnAgentModal } from "./components/SpawnAgentModal";
import { TeamTemplateModal } from "./components/TeamTemplateModal";
import { ToastContainer } from "./components/ToastContainer";
import { useKeyboardShortcuts } from "./hooks/useKeyboardShortcuts";
import { AgentSession, RecentSpawn, useVexStore } from "./store/useVexStore";

export function App() {
  const repos = useVexStore((s) => s.repos);
  const selectedRepoId = useVexStore((s) => s.selectedRepoId);
  const gridLayout = useVexStore((s) => s.gridLayout);
  const isSidebarOpen = useVexStore((s) => s.isSidebarOpen);
  const agents = useVexStore((s) => s.agents);
  const focusedAgentId = useVexStore((s) => s.focusedAgentId);
  const maximizedAgentId = useVexStore((s) => s.maximizedAgentId);
  const setFocusedAgent = useVexStore((s) => s.setFocusedAgent);
  const toggleMaximizeAgent = useVexStore((s) => s.toggleMaximizeAgent);
  const toggleSidebar = useVexStore((s) => s.toggleSidebar);
  const spawnAgent = useVexStore((s) => s.spawnAgent);
  const killAgent = useVexStore((s) => s.killAgent);
  const notify = useVexStore((s) => s.notify);
  const tickActiveProviderUsage = useVexStore((s) => s.tickActiveProviderUsage);

  const [orphanedWorktrees, setOrphanedWorktrees] = useState<
    Array<WorktreeInfo & { repoPath: string; repoName: string }>
  >([]);

  useEffect(() => {
    if (repos.length === 0) return;
    let cancelled = false;
    const activePaths = new Set(
      useVexStore
        .getState()
        .agents.map((a) => a.worktreePath)
        .filter(Boolean)
    );

    Promise.allSettled(
      repos.map(async (repo) => {
        const list = await ipc.listGitWorktrees({ repoPath: repo.path });
        return list
          .filter((wt) => !activePaths.has(wt.worktreePath))
          .map((wt) => ({
            ...wt,
            repoPath: repo.path,
            repoName: repo.name,
          }));
      })
    ).then((results) => {
      if (cancelled) return;
      const orphans: Array<WorktreeInfo & { repoPath: string; repoName: string }> =
        [];
      for (const res of results) {
        if (res.status === "fulfilled") orphans.push(...res.value);
      }
      setOrphanedWorktrees(orphans);
    });

    return () => {
      cancelled = true;
    };
    // Only reconcile on initial mount / repo list change
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [repos.length]);

  useEffect(() => {
    const timer = window.setInterval(() => {
      tickActiveProviderUsage(5);
    }, 5000);
    return () => window.clearInterval(timer);
  }, [tickActiveProviderUsage]);

  const [isAddRepoOpen, setIsAddRepoOpen] = useState(false);
  const [isSpawnOpen, setIsSpawnOpen] = useState(false);
  const [spawnDefaultRepoId, setSpawnDefaultRepoId] = useState<string | null>(
    null
  );
  const [isCommandPaletteOpen, setIsCommandPaletteOpen] = useState(false);
  const [isTeamModalOpen, setIsTeamModalOpen] = useState(false);
  const [paletteTargetAgentId, setPaletteTargetAgentId] = useState<
    string | null
  >(null);
  const [isShortcutsOpen, setIsShortcutsOpen] = useState(false);
  const [agentToClose, setAgentToClose] = useState<AgentSession | null>(null);
  const [previewTarget, setPreviewTarget] = useState<{
    repoPath: string;
    relativePath: string;
  } | null>(null);
  const [isPreviewExpanded, setIsPreviewExpanded] = useState(false);

  const visibleAgents = useMemo(
    () =>
      selectedRepoId
        ? agents.filter((a) => a.repoId === selectedRepoId)
        : agents,
    [agents, selectedRepoId]
  );

  const maximizedAgent = maximizedAgentId
    ? visibleAgents.find((a) => a.sessionId === maximizedAgentId)
    : null;

  const handleOpenSpawn = useCallback(
    (repoId?: string) => {
      if (repos.length === 0) {
        setIsAddRepoOpen(true);
        return;
      }
      setSpawnDefaultRepoId(repoId ?? selectedRepoId ?? repos[0]?.id ?? null);
      setIsSpawnOpen(true);
    },
    [repos, selectedRepoId]
  );

  const handleRequestCloseAgent = useCallback(
    (agent: AgentSession) => {
      if (agent.worktreePath || agent.status === "running") {
        setAgentToClose(agent);
      } else {
        killAgent(agent.sessionId);
      }
    },
    [killAgent]
  );

  const handleCloseFocusedAgent = useCallback(() => {
    const target =
      agents.find((a) => a.sessionId === focusedAgentId) ??
      visibleAgents[0] ??
      null;
    if (!target) return;
    handleRequestCloseAgent(target);
  }, [agents, focusedAgentId, visibleAgents, handleRequestCloseAgent]);

  const handleFocusAgentByIndex = useCallback(
    (index: number) => {
      const target = visibleAgents[index];
      if (!target) return;

      if (maximizedAgentId && maximizedAgentId !== target.sessionId) {
        toggleMaximizeAgent(target.sessionId);
      } else {
        setFocusedAgent(target.sessionId);
      }
    },
    [visibleAgents, maximizedAgentId, setFocusedAgent, toggleMaximizeAgent]
  );

  const handleRespawnRecent = useCallback(
    async (recent: RecentSpawn) => {
      const repo = repos.find((r) => r.id === recent.repoId);
      if (!repo) {
        notify("error", "Original repository is no longer configured");
        return;
      }
      const sessionId = crypto.randomUUID();
      if (recent.isolateWorktree) {
        try {
          const wt = await ipc.createGitWorktree({
            repoPath: repo.path,
            sessionId,
            taskName: recent.name,
          });
          spawnAgent({
            sessionId,
            name: recent.name,
            repoId: repo.id,
            cwd: wt.worktreePath,
            shellCmd: recent.shellCmd,
            provider: recent.provider,
            initialPrompt: recent.initialPrompt,
            worktreePath: wt.worktreePath,
            worktreeBranch: wt.branchName,
          });
        } catch (err) {
          const msg = err instanceof Error ? err.message : String(err);
          notify("error", `Failed to respawn worktree: ${msg}`);
        }
      } else {
        spawnAgent({
          sessionId,
          name: recent.name,
          repoId: repo.id,
          shellCmd: recent.shellCmd,
          provider: recent.provider,
          initialPrompt: recent.initialPrompt,
        });
      }
    },
    [repos, spawnAgent, notify]
  );

  const handleToggleMaximizeFocused = useCallback(() => {
    const targetId = focusedAgentId ?? visibleAgents[0]?.sessionId ?? null;
    if (!targetId) return;
    toggleMaximizeAgent(targetId);
  }, [focusedAgentId, visibleAgents, toggleMaximizeAgent]);

  const shortcutHandlers = useMemo(
    () => ({
      onNewAgent: () => handleOpenSpawn(),
      onCloseFocusedAgent: handleCloseFocusedAgent,
      onToggleSidebar: toggleSidebar,
      onOpenCommandPalette: () => {
        setPaletteTargetAgentId(null);
        setIsCommandPaletteOpen((v) => !v);
      },
      onToggleShortcutsHelp: () => setIsShortcutsOpen((v) => !v),
      onToggleMaximizeFocused: handleToggleMaximizeFocused,
      onFocusAgentByIndex: handleFocusAgentByIndex,
    }),
    [
      handleOpenSpawn,
      handleCloseFocusedAgent,
      toggleSidebar,
      handleToggleMaximizeFocused,
      handleFocusAgentByIndex,
    ]
  );

  useKeyboardShortcuts(shortcutHandlers);

  const gridColsClass =
    gridLayout === "focus"
      ? "grid-cols-1"
      : gridLayout === "split"
        ? "grid-cols-1 md:grid-cols-2"
        : "grid-cols-1 md:grid-cols-2 md:grid-rows-2";

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-[#09090b] text-zinc-100">
      <Header
        onOpenSpawnAgent={() => handleOpenSpawn()}
        onOpenTeamTemplates={() => setIsTeamModalOpen(true)}
        onOpenCommandPalette={() => {
          setPaletteTargetAgentId(null);
          setIsCommandPaletteOpen(true);
        }}
        onOpenShortcuts={() => setIsShortcutsOpen(true)}
      />

      <div className="flex min-h-0 flex-1">
        {isSidebarOpen && (
          <Sidebar
            onOpenAddRepo={() => setIsAddRepoOpen(true)}
            onQuickSpawn={(repoId) => handleOpenSpawn(repoId)}
            onSelectFile={(repoPath, relativePath) =>
              setPreviewTarget({ repoPath, relativePath })
            }
          />
        )}

        {/* Central Agent Grid / Split View + Optional Docked File Viewer */}
        <main className="flex min-w-0 flex-1 flex-col overflow-hidden bg-[#09090b] p-3">
          {orphanedWorktrees.length > 0 && (
            <div className="mb-2.5 flex shrink-0 items-center justify-between rounded-md border border-amber-500/30 bg-amber-500/10 px-3 py-1.5 text-xs text-amber-200">
              <div className="flex items-center gap-2">
                <GitBranch className="h-3.5 w-3.5 text-amber-400" />
                <span>
                  Found <strong>{orphanedWorktrees.length}</strong> orphaned Vex{" "}
                  {orphanedWorktrees.length === 1 ? "worktree" : "worktrees"}{" "}
                  from a previous session.
                </span>
              </div>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={async () => {
                    const targets = [...orphanedWorktrees];
                    setOrphanedWorktrees([]);
                    await Promise.allSettled(
                      targets.map((wt) =>
                        ipc.removeGitWorktree({
                          repoPath: wt.repoPath,
                          worktreePath: wt.worktreePath,
                          branchName: wt.branchName,
                          deleteBranch: false,
                        })
                      )
                    );
                    notify(
                      "success",
                      `Cleaned up ${targets.length} orphaned worktree(s)`
                    );
                  }}
                  className="inline-flex items-center gap-1 rounded bg-amber-500/20 px-2 py-0.5 text-[11px] font-medium text-amber-100 hover:bg-amber-500/30"
                >
                  <Trash2 className="h-3 w-3" />
                  Clean up
                </button>
                <button
                  type="button"
                  onClick={() => setOrphanedWorktrees([])}
                  title="Dismiss"
                  className="rounded p-0.5 text-amber-300/70 hover:bg-amber-500/20 hover:text-amber-100"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          )}
          <div className="min-h-0 flex-1 overflow-hidden">
          {previewTarget && (isPreviewExpanded || visibleAgents.length === 0) ? (
            <FilePreviewPane
              repoPath={previewTarget.repoPath}
              relativePath={previewTarget.relativePath}
              isExpanded={isPreviewExpanded}
              onToggleExpand={() => setIsPreviewExpanded((v) => !v)}
              onClose={() => {
                setPreviewTarget(null);
                setIsPreviewExpanded(false);
              }}
            />
          ) : (
            <div className="flex h-full gap-3">
              <div className="min-w-0 flex-1 overflow-y-auto">
                {visibleAgents.length === 0 ? (
                  <div className="flex h-full flex-col items-center justify-center rounded-lg border border-dashed border-[#27272a] bg-zinc-950/40 p-8 text-center">
                    <div className="mb-3 flex h-11 w-11 items-center justify-center rounded-lg border border-[#27272a] bg-zinc-900 text-indigo-400">
                      <TerminalSquare className="h-5 w-5" />
                    </div>
                    <h2 className="text-sm font-semibold text-zinc-200">
                      {repos.length === 0
                        ? "Welcome to VEX"
                        : "No active agents in this view"}
                    </h2>
                    <p className="mt-1 max-w-sm text-xs text-zinc-500">
                      {repos.length === 0
                        ? "Add a local Git repository in the sidebar to orchestrate multiple AI coding agents in parallel."
                        : "Spawn a new agent terminal bound to any configured repository (⌘N)."}
                    </p>

                    <div className="mt-4 flex items-center gap-2">
                      {repos.length === 0 ? (
                        <button
                          type="button"
                          onClick={() => setIsAddRepoOpen(true)}
                          className="inline-flex items-center gap-1.5 rounded-md bg-indigo-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-indigo-500"
                        >
                          <FolderPlus className="h-3.5 w-3.5" />
                          Add Repository
                        </button>
                      ) : (
                        <button
                          type="button"
                          onClick={() => handleOpenSpawn()}
                          className="inline-flex items-center gap-1.5 rounded-md bg-indigo-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-indigo-500"
                        >
                          <Plus className="h-3.5 w-3.5" />
                          Spawn Agent
                        </button>
                      )}
                    </div>
                  </div>
                ) : maximizedAgent ? (
                  <div className="h-full w-full">
                    <AgentCard
                      agent={maximizedAgent}
                      onOpenSnippets={(sessionId) => {
                        setPaletteTargetAgentId(sessionId);
                        setIsCommandPaletteOpen(true);
                      }}
                      onSelectFile={(repoPath, relativePath) =>
                        setPreviewTarget({ repoPath, relativePath })
                      }
                      onRequestClose={handleRequestCloseAgent}
                    />
                  </div>
                ) : (
                  <div
                    className={`grid h-full auto-rows-fr gap-3 ${gridColsClass}`}
                  >
                    {visibleAgents.map((agent, index) => (
                      <AgentCard
                        key={agent.sessionId}
                        agent={agent}
                        shortcutIndex={index + 1}
                        onOpenSnippets={(sessionId) => {
                          setPaletteTargetAgentId(sessionId);
                          setIsCommandPaletteOpen(true);
                        }}
                        onSelectFile={(repoPath, relativePath) =>
                          setPreviewTarget({ repoPath, relativePath })
                        }
                        onRequestClose={handleRequestCloseAgent}
                      />
                    ))}
                  </div>
                )}
              </div>

              {previewTarget && (
                <div className="h-full w-[46%] min-w-[320px] max-w-[720px] shrink-0">
                  <FilePreviewPane
                    repoPath={previewTarget.repoPath}
                    relativePath={previewTarget.relativePath}
                    isExpanded={isPreviewExpanded}
                    onToggleExpand={() => setIsPreviewExpanded((v) => !v)}
                    onClose={() => {
                      setPreviewTarget(null);
                      setIsPreviewExpanded(false);
                    }}
                  />
                </div>
              )}
            </div>
          )}
          </div>
        </main>
      </div>

      <AddRepoModal
        isOpen={isAddRepoOpen}
        onClose={() => setIsAddRepoOpen(false)}
      />

      <SpawnAgentModal
        isOpen={isSpawnOpen}
        defaultRepoId={spawnDefaultRepoId}
        onClose={() => setIsSpawnOpen(false)}
      />

      <CommandPaletteModal
        isOpen={isCommandPaletteOpen}
        targetAgentId={paletteTargetAgentId}
        onOpenSpawnAgent={() => handleOpenSpawn()}
        onOpenTeamTemplates={() => setIsTeamModalOpen(true)}
        onRespawnRecent={handleRespawnRecent}
        onSelectFile={(repoPath, relativePath) =>
          setPreviewTarget({ repoPath, relativePath })
        }
        onClose={() => setIsCommandPaletteOpen(false)}
      />

      <TeamTemplateModal
        isOpen={isTeamModalOpen}
        defaultRepoId={selectedRepoId}
        onClose={() => setIsTeamModalOpen(false)}
      />

      <ShortcutsModal
        isOpen={isShortcutsOpen}
        onClose={() => setIsShortcutsOpen(false)}
      />

      <CloseAgentModal
        agent={agentToClose}
        onCancel={() => setAgentToClose(null)}
        onConfirm={async (options) => {
          if (!agentToClose) return;
          const id = agentToClose.sessionId;
          setAgentToClose(null);
          await killAgent(id, options);
        }}
      />

      <ToastContainer />
    </div>
  );
}

export default App;
