import { FormEvent, useEffect, useMemo, useState } from "react";
import {
  Check,
  Columns2,
  FileCode2,
  FolderGit2,
  Layers,
  LayoutGrid,
  PanelLeft,
  Pencil,
  Plus,
  Radio,
  RotateCcw,
  Search,
  Send,
  Square,
  Terminal,
  Trash2,
  Users,
  X,
  Zap,
} from "lucide-react";
import { FileTreeNode, ipc } from "../lib/ipc";
import { PromptSnippet, RecentSpawn, useVexStore } from "../store/useVexStore";

interface CommandPaletteModalProps {
  isOpen: boolean;
  targetAgentId?: string | null;
  onOpenSpawnAgent: () => void;
  onOpenTeamTemplates: () => void;
  onRespawnRecent: (recent: RecentSpawn) => void;
  onSelectFile: (repoPath: string, relativePath: string) => void;
  onClose: () => void;
}

interface FlatFileItem {
  repoId: string;
  repoName: string;
  repoPath: string;
  relativePath: string;
  name: string;
}

function flattenFiles(
  nodes: FileTreeNode[],
  repoId: string,
  repoName: string,
  repoPath: string,
  out: FlatFileItem[]
) {
  for (const node of nodes) {
    if (node.isDir) {
      if (node.children) {
        flattenFiles(node.children, repoId, repoName, repoPath, out);
      }
    } else {
      out.push({
        repoId,
        repoName,
        repoPath,
        relativePath: node.path,
        name: node.name,
      });
    }
  }
}

type BroadcastScope = "focused" | "repo" | "all";

interface QuickAction {
  id: string;
  label: string;
  subtitle?: string;
  shortcut?: string;
  Icon: typeof Terminal;
  run: () => void;
}

export function CommandPaletteModal({
  isOpen,
  targetAgentId,
  onOpenSpawnAgent,
  onOpenTeamTemplates,
  onRespawnRecent,
  onSelectFile,
  onClose,
}: CommandPaletteModalProps) {
  const snippets = useVexStore((s) => s.snippets);
  const recentSpawns = useVexStore((s) => s.recentSpawns);
  const agents = useVexStore((s) => s.agents);
  const repos = useVexStore((s) => s.repos);
  const selectedRepoId = useVexStore((s) => s.selectedRepoId);
  const focusedAgentId = useVexStore((s) => s.focusedAgentId);
  const selectRepo = useVexStore((s) => s.selectRepo);
  const setGridLayout = useVexStore((s) => s.setGridLayout);
  const toggleSidebar = useVexStore((s) => s.toggleSidebar);
  const addSnippet = useVexStore((s) => s.addSnippet);
  const updateSnippet = useVexStore((s) => s.updateSnippet);
  const deleteSnippet = useVexStore((s) => s.deleteSnippet);

  const [query, setQuery] = useState("");
  const [scope, setScope] = useState<BroadcastScope>("focused");
  const [editingId, setEditingId] = useState<string | null>(null);
  const [isCreating, setIsCreating] = useState(false);
  const [draftTitle, setDraftTitle] = useState("");
  const [draftPrompt, setDraftPrompt] = useState("");
  const [repoFiles, setRepoFiles] = useState<FlatFileItem[]>([]);
  const [selectedIndex, setSelectedIndex] = useState(0);

  const activeAgents = useMemo(
    () =>
      agents.filter((a) => a.status !== "exited" && a.status !== "error"),
    [agents]
  );

  const selectedRepo = repos.find((r) => r.id === selectedRepoId) ?? null;

  const repoActiveAgents = useMemo(
    () =>
      selectedRepoId
        ? activeAgents.filter((a) => a.repoId === selectedRepoId)
        : activeAgents,
    [activeAgents, selectedRepoId]
  );

  const resolvedTargetId =
    targetAgentId ?? focusedAgentId ?? activeAgents[0]?.sessionId ?? null;
  const targetAgent =
    agents.find((a) => a.sessionId === resolvedTargetId) ?? null;

  useEffect(() => {
    if (!isOpen) return;
    const targetRepos = selectedRepo ? [selectedRepo] : repos;
    if (targetRepos.length === 0) {
      setRepoFiles([]);
      return;
    }

    let cancelled = false;
    Promise.allSettled(
      targetRepos.map(async (r) => {
        const tree = await ipc.getRepoTree({
          path: r.path,
        });
        const items: FlatFileItem[] = [];
        flattenFiles(tree, r.id, r.name, r.path, items);
        return items;
      })
    ).then((results) => {
      if (cancelled) return;
      const merged: FlatFileItem[] = [];
      for (const res of results) {
        if (res.status === "fulfilled") {
          merged.push(...res.value);
        }
      }
      setRepoFiles(merged);
    });

    return () => {
      cancelled = true;
    };
  }, [isOpen, selectedRepo, repos]);

  const filteredFiles = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return repoFiles.slice(0, 6);
    return repoFiles
      .filter(
        (f) =>
          f.relativePath.toLowerCase().includes(q) ||
          f.repoName.toLowerCase().includes(q)
      )
      .slice(0, 15);
  }, [repoFiles, query]);

  useEffect(() => {
    if (isOpen) {
      setQuery("");
      setSelectedIndex(0);
      setIsCreating(false);
      setEditingId(null);
      setDraftTitle("");
      setDraftPrompt("");
      if (targetAgentId) {
        setScope("focused");
      }
    }
  }, [isOpen, targetAgentId]);

  useEffect(() => {
    if (!isOpen) return;
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        if (isCreating || editingId) {
          setIsCreating(false);
          setEditingId(null);
        } else {
          onClose();
        }
      }
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [isOpen, isCreating, editingId, onClose]);

  const filteredSnippets = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return snippets;
    return snippets.filter(
      (s) =>
        s.title.toLowerCase().includes(q) || s.prompt.toLowerCase().includes(q)
    );
  }, [snippets, query]);

  const quickActions = useMemo<QuickAction[]>(() => {
    const lastRecent = recentSpawns[0];
    const actions: QuickAction[] = [
      {
        id: "action-spawn",
        label: "Spawn New Agent",
        subtitle: "Open agent launcher modal",
        shortcut: "⌘N",
        Icon: Terminal,
        run: () => {
          onClose();
          onOpenSpawnAgent();
        },
      },
      ...(lastRecent
        ? [
            {
              id: "action-respawn-last",
              label: `Respawn Last Agent: ${lastRecent.name}`,
              subtitle: lastRecent.shellCmd || "shell",
              Icon: RotateCcw,
              run: () => {
                onClose();
                onRespawnRecent(lastRecent);
              },
            },
          ]
        : []),
      {
        id: "action-team-templates",
        label: "Launch Team Template...",
        subtitle: "Spawn multiple coordinated agents at once",
        Icon: Users,
        run: () => {
          onClose();
          onOpenTeamTemplates();
        },
      },
      {
        id: "action-sidebar",
        label: "Toggle Sidebar",
        subtitle: "Show or hide workspaces & file tree",
        shortcut: "⌘B",
        Icon: PanelLeft,
        run: () => {
          toggleSidebar();
          onClose();
        },
      },
      {
        id: "layout-focus",
        label: "Layout: Focus (1×1)",
        Icon: Square,
        run: () => {
          setGridLayout("focus");
          onClose();
        },
      },
      {
        id: "layout-split",
        label: "Layout: Split (2×1)",
        Icon: Columns2,
        run: () => {
          setGridLayout("split");
          onClose();
        },
      },
      {
        id: "layout-grid",
        label: "Layout: Grid (2×2)",
        Icon: LayoutGrid,
        run: () => {
          setGridLayout("grid");
          onClose();
        },
      },
      {
        id: "repo-all",
        label: "Switch Workspace: All Workspaces",
        Icon: Layers,
        run: () => {
          selectRepo(null);
          onClose();
        },
      },
      ...repos.map((r) => ({
        id: `repo-${r.id}`,
        label: `Switch Workspace: ${r.name}`,
        subtitle: r.branch,
        Icon: FolderGit2,
        run: () => {
          selectRepo(r.id);
          onClose();
        },
      })),
    ];

    const q = query.trim().toLowerCase();
    if (!q) return actions.slice(0, 5);
    return actions.filter(
      (a) =>
        a.label.toLowerCase().includes(q) ||
        (a.subtitle && a.subtitle.toLowerCase().includes(q))
    );
  }, [
    query,
    repos,
    recentSpawns,
    onClose,
    onOpenSpawnAgent,
    onOpenTeamTemplates,
    onRespawnRecent,
    toggleSidebar,
    setGridLayout,
    selectRepo,
  ]);

  if (!isOpen) return null;

  const recipients =
    scope === "all"
      ? activeAgents
      : scope === "repo"
        ? repoActiveAgents
        : targetAgent
          ? [targetAgent]
          : [];

  const sendPrompt = async (promptText: string) => {
    if (recipients.length === 0) return;
    const payload = `${promptText.trim()}\r`;
    await Promise.allSettled(
      recipients.map((agent) =>
        ipc.writeToSession({
          sessionId: agent.sessionId,
          data: payload,
        })
      )
    );
    onClose();
  };

  const startCreate = () => {
    setEditingId(null);
    setDraftTitle("");
    setDraftPrompt("");
    setIsCreating(true);
  };

  const startEdit = (snippet: PromptSnippet) => {
    setIsCreating(false);
    setEditingId(snippet.id);
    setDraftTitle(snippet.title);
    setDraftPrompt(snippet.prompt);
  };

  const handleSaveSnippet = (e: FormEvent) => {
    e.preventDefault();
    if (!draftTitle.trim() || !draftPrompt.trim()) return;
    if (editingId) {
      updateSnippet(editingId, draftTitle, draftPrompt);
      setEditingId(null);
    } else {
      addSnippet(draftTitle, draftPrompt);
      setIsCreating(false);
    }
    setDraftTitle("");
    setDraftPrompt("");
  };

  const canSend = recipients.length > 0;

  // Build ordered navigable items for ArrowUp / ArrowDown / Enter keyboard navigation
  const navEntries: Array<{ key: string; run: () => void }> = [];
  if (query.trim() && canSend) {
    navEntries.push({
      key: "custom-prompt",
      run: () => sendPrompt(query),
    });
  }
  for (const s of filteredSnippets) {
    navEntries.push({
      key: `snippet:${s.id}`,
      run: () => {
        if (canSend) sendPrompt(s.prompt);
      },
    });
  }
  for (const f of filteredFiles) {
    navEntries.push({
      key: `file:${f.repoId}:${f.relativePath}`,
      run: () => {
        onSelectFile(f.repoPath, f.relativePath);
        onClose();
      },
    });
  }
  for (const a of quickActions) {
    navEntries.push({
      key: `action:${a.id}`,
      run: a.run,
    });
  }

  const clampedIndex =
    navEntries.length === 0
      ? -1
      : Math.min(selectedIndex, navEntries.length - 1);
  const activeNavKey = clampedIndex >= 0 ? navEntries[clampedIndex].key : null;

  const handleInputKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (navEntries.length === 0) return;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setSelectedIndex((prev) => (prev + 1) % navEntries.length);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSelectedIndex(
        (prev) => (prev - 1 + navEntries.length) % navEntries.length
      );
    } else if (e.key === "Enter" && !isCreating && !editingId) {
      if (clampedIndex >= 0) {
        e.preventDefault();
        navEntries[clampedIndex].run();
      }
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/70 pt-14 backdrop-blur-xs"
      onClick={onClose}
    >
      <div
        className="w-full max-w-xl overflow-hidden rounded-lg border border-[#27272a] bg-zinc-950 shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Search / Command Bar */}
        <div className="flex items-center gap-2 border-b border-[#27272a] px-3.5 py-2.5">
          <Search className="h-4 w-4 shrink-0 text-indigo-400" />
          <input
            type="text"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSelectedIndex(0);
            }}
            onKeyDown={handleInputKeyDown}
            placeholder="Run command, switch workspace, or inject prompt..."
            autoFocus
            className="min-w-0 flex-1 bg-transparent text-xs text-zinc-100 placeholder:text-zinc-500 focus:outline-none"
          />
          <button
            type="button"
            onClick={startCreate}
            className="inline-flex items-center gap-1 rounded border border-[#27272a] bg-zinc-900 px-2 py-1 text-[11px] font-medium text-zinc-200 hover:border-zinc-700 hover:bg-zinc-800"
          >
            <Plus className="h-3 w-3" />
            New Snippet
          </button>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-zinc-500 hover:bg-zinc-900 hover:text-zinc-200"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Target / Broadcast Scope Bar */}
        <div className="flex items-center justify-between gap-2 border-b border-[#27272a] bg-[#09090b] px-3.5 py-2 text-[11px]">
          <div className="flex min-w-0 items-center gap-2 text-zinc-400">
            <Zap className="h-3.5 w-3.5 shrink-0 text-amber-400" />
            {scope === "all" ? (
              <span className="truncate">
                Broadcast to{" "}
                <strong className="text-zinc-200">
                  {activeAgents.length} active
                </strong>{" "}
                agents
              </span>
            ) : scope === "repo" ? (
              <span className="truncate">
                Broadcast to{" "}
                <strong className="text-zinc-200">
                  {repoActiveAgents.length}
                </strong>{" "}
                in{" "}
                <strong className="text-indigo-300">
                  {selectedRepo?.name ?? "All"}
                </strong>
              </span>
            ) : targetAgent ? (
              <span className="truncate">
                Target:{" "}
                <strong className="text-zinc-200">{targetAgent.name}</strong>{" "}
                <span className="text-zinc-500">({targetAgent.repoName})</span>
              </span>
            ) : (
              <span className="truncate text-zinc-500">
                No active agent selected
              </span>
            )}
          </div>

          <div className="flex shrink-0 items-center rounded border border-[#27272a] bg-zinc-950 p-0.5 text-[10px]">
            <button
              type="button"
              onClick={() => setScope("focused")}
              className={`rounded px-2 py-0.5 font-medium transition-colors ${
                scope === "focused"
                  ? "bg-zinc-800 text-zinc-100"
                  : "text-zinc-500 hover:text-zinc-300"
              }`}
            >
              Focused
            </button>
            {selectedRepo && (
              <button
                type="button"
                onClick={() => setScope("repo")}
                className={`inline-flex items-center gap-1 rounded px-2 py-0.5 font-medium transition-colors ${
                  scope === "repo"
                    ? "bg-indigo-500/20 text-indigo-300"
                    : "text-zinc-500 hover:text-zinc-300"
                }`}
              >
                <Radio className="h-2.5 w-2.5" />
                Repo
              </button>
            )}
            <button
              type="button"
              onClick={() => setScope("all")}
              className={`inline-flex items-center gap-1 rounded px-2 py-0.5 font-medium transition-colors ${
                scope === "all"
                  ? "bg-indigo-500/20 text-indigo-300"
                  : "text-zinc-500 hover:text-zinc-300"
              }`}
            >
              <Radio className="h-2.5 w-2.5" />
              All
            </button>
          </div>
        </div>

        {/* Create / Edit Snippet Form */}
        {(isCreating || editingId) && (
          <form
            onSubmit={handleSaveSnippet}
            className="space-y-2.5 border-b border-[#27272a] bg-zinc-900/40 p-3.5"
          >
            <div className="flex items-center justify-between">
              <span className="text-[11px] font-semibold text-zinc-300">
                {editingId ? "Edit Snippet" : "Create Prompt Snippet"}
              </span>
              <button
                type="button"
                onClick={() => {
                  setIsCreating(false);
                  setEditingId(null);
                }}
                className="text-[11px] text-zinc-500 hover:text-zinc-300"
              >
                Cancel
              </button>
            </div>
            <input
              type="text"
              value={draftTitle}
              onChange={(e) => setDraftTitle(e.target.value)}
              placeholder="Snippet title (e.g. Security audit)"
              required
              className="w-full rounded border border-[#27272a] bg-[#09090b] px-2.5 py-1.5 text-xs text-zinc-100 placeholder:text-zinc-600 focus:border-indigo-500 focus:outline-none"
            />
            <textarea
              value={draftPrompt}
              onChange={(e) => setDraftPrompt(e.target.value)}
              rows={2}
              placeholder="Prompt text to inject into the agent terminal..."
              required
              className="w-full resize-none rounded border border-[#27272a] bg-[#09090b] px-2.5 py-1.5 text-xs text-zinc-100 placeholder:text-zinc-600 focus:border-indigo-500 focus:outline-none"
            />
            <div className="flex justify-end">
              <button
                type="submit"
                className="inline-flex items-center gap-1 rounded bg-indigo-600 px-2.5 py-1 text-[11px] font-medium text-white hover:bg-indigo-500"
              >
                <Check className="h-3 w-3" />
                Save Snippet
              </button>
            </div>
          </form>
        )}

        {/* Commands & Snippets List */}
        <div className="max-h-96 overflow-y-auto p-2 space-y-3">
          {query.trim() && (
            <button
              type="button"
              disabled={!canSend}
              onClick={() => sendPrompt(query)}
              className={`flex w-full items-center justify-between rounded-md border px-3 py-2 text-left text-xs text-indigo-200 transition-colors hover:bg-indigo-500/20 disabled:cursor-not-allowed disabled:opacity-40 ${
                activeNavKey === "custom-prompt"
                  ? "border-indigo-500/60 bg-indigo-500/20"
                  : "border-indigo-500/30 bg-indigo-500/10"
              }`}
            >
              <span className="truncate">
                Send custom prompt:{" "}
                <span className="font-mono text-indigo-100">
                  &ldquo;{query.trim()}&rdquo;
                </span>
              </span>
              <Send className="h-3.5 w-3.5 shrink-0" />
            </button>
          )}

          {/* Prompt Snippets Section */}
          <div>
            <div className="px-2 pb-1 text-[10px] font-semibold tracking-wider text-zinc-500 uppercase">
              Prompt Snippets
            </div>
            {filteredSnippets.length === 0 ? (
              <div className="py-3 text-center text-xs text-zinc-600">
                No matching snippets.
              </div>
            ) : (
              <div className="space-y-0.5">
                {filteredSnippets.map((snippet) => (
                  <div
                    key={snippet.id}
                    className={`group flex items-start justify-between gap-2 rounded-md border px-3 py-1.5 transition-colors ${
                      activeNavKey === `snippet:${snippet.id}`
                        ? "border-indigo-500/50 bg-indigo-500/10"
                        : "border-transparent hover:border-[#27272a] hover:bg-zinc-900/70"
                    }`}
                  >
                    <button
                      type="button"
                      disabled={!canSend}
                      onClick={() => sendPrompt(snippet.prompt)}
                      className="min-w-0 flex-1 text-left disabled:cursor-not-allowed disabled:opacity-50"
                    >
                      <div className="text-xs font-medium text-zinc-100">
                        {snippet.title}
                      </div>
                      <div className="mt-0.5 line-clamp-1 text-[11px] text-zinc-500">
                        {snippet.prompt}
                      </div>
                    </button>

                    <div className="flex shrink-0 items-center gap-1 opacity-0 transition-opacity group-hover:opacity-100">
                      <button
                        type="button"
                        onClick={() => startEdit(snippet)}
                        title="Edit snippet"
                        className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
                      >
                        <Pencil className="h-3 w-3" />
                      </button>
                      <button
                        type="button"
                        onClick={() => deleteSnippet(snippet.id)}
                        title="Delete snippet"
                        className="rounded p-1 text-zinc-400 hover:bg-rose-500/15 hover:text-rose-400"
                      >
                        <Trash2 className="h-3 w-3" />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* Project Files Section */}
          {filteredFiles.length > 0 && (
            <div>
              <div className="px-2 pb-1 text-[10px] font-semibold tracking-wider text-zinc-500 uppercase">
                Project Files
              </div>
              <div className="space-y-0.5">
                {filteredFiles.map((file) => (
                  <button
                    key={`${file.repoId}:${file.relativePath}`}
                    type="button"
                    onClick={() => {
                      onSelectFile(file.repoPath, file.relativePath);
                      onClose();
                    }}
                    className={`flex w-full items-center justify-between gap-2 rounded-md border px-3 py-1.5 text-left transition-colors ${
                      activeNavKey === `file:${file.repoId}:${file.relativePath}`
                        ? "border-indigo-500/50 bg-indigo-500/10"
                        : "border-transparent hover:border-[#27272a] hover:bg-zinc-900/70"
                    }`}
                  >
                    <div className="flex min-w-0 items-center gap-2.5">
                      <FileCode2 className="h-3.5 w-3.5 shrink-0 text-sky-400" />
                      <span className="truncate font-mono text-xs text-zinc-200">
                        {file.relativePath}
                      </span>
                    </div>
                    {!selectedRepo && (
                      <span className="shrink-0 rounded border border-[#27272a] bg-zinc-900 px-1.5 py-0.5 text-[10px] text-zinc-400">
                        {file.repoName}
                      </span>
                    )}
                  </button>
                ))}
              </div>
            </div>
          )}

          {/* Quick Actions & Workspaces Section */}
          {quickActions.length > 0 && (
            <div>
              <div className="px-2 pb-1 text-[10px] font-semibold tracking-wider text-zinc-500 uppercase">
                Commands &amp; Workspaces
              </div>
              <div className="space-y-0.5">
                {quickActions.map((action) => {
                  const Icon = action.Icon;
                  return (
                    <button
                      key={action.id}
                      type="button"
                      onClick={action.run}
                      className={`flex w-full items-center justify-between rounded-md border px-3 py-1.5 text-left transition-colors ${
                        activeNavKey === `action:${action.id}`
                          ? "border-indigo-500/50 bg-indigo-500/10"
                          : "border-transparent hover:border-[#27272a] hover:bg-zinc-900/70"
                      }`}
                    >
                      <div className="flex min-w-0 items-center gap-2.5">
                        <Icon className="h-3.5 w-3.5 shrink-0 text-indigo-400" />
                        <span className="truncate text-xs text-zinc-200">
                          {action.label}
                        </span>
                        {action.subtitle && (
                          <span className="truncate font-mono text-[10px] text-zinc-500">
                            {action.subtitle}
                          </span>
                        )}
                      </div>
                      {action.shortcut && (
                        <kbd className="rounded border border-[#27272a] bg-zinc-900 px-1.5 py-0.5 font-mono text-[10px] text-zinc-400">
                          {action.shortcut}
                        </kbd>
                      )}
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
