import { useEffect, useState } from "react";
import {
  Copy,
  FileDiff,
  FolderGit2,
  GitBranch,
  Maximize2,
  Minimize2,
  Terminal,
  X,
  Zap,
} from "lucide-react";
import { GitDiffStats, ipc } from "../lib/ipc";
import { AgentSession, useVexStore } from "../store/useVexStore";
import { readTerminalBuffer, TerminalPane } from "./TerminalPane";

interface AgentCardProps {
  agent: AgentSession;
  shortcutIndex?: number;
  onOpenSnippets: (sessionId: string) => void;
  onSelectFile: (repoPath: string, relativePath: string) => void;
  onRequestClose: (agent: AgentSession) => void;
}

const STATUS_BADGE: Record<
  AgentSession["status"],
  { dotClass: string; label: string; pillClass?: string }
> = {
  starting: {
    dotClass: "bg-amber-400 animate-pulse",
    label: "starting",
  },
  running: {
    dotClass: "bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.6)]",
    label: "running",
  },
  waiting_input: {
    dotClass: "bg-amber-400 animate-pulse shadow-[0_0_8px_rgba(251,191,36,0.7)]",
    label: "waiting for input",
    pillClass: "border-amber-500/40 bg-amber-500/15 text-amber-300",
  },
  idle: {
    dotClass: "bg-sky-400/80",
    label: "idle",
    pillClass: "border-sky-500/30 bg-sky-500/10 text-sky-300",
  },
  exited: {
    dotClass: "bg-zinc-500",
    label: "exited",
  },
  error: {
    dotClass: "bg-rose-500",
    label: "error",
  },
};

export function AgentCard({
  agent,
  shortcutIndex,
  onOpenSnippets,
  onSelectFile,
  onRequestClose,
}: AgentCardProps) {
  const focusedAgentId = useVexStore((s) => s.focusedAgentId);
  const maximizedAgentId = useVexStore((s) => s.maximizedAgentId);
  const setFocusedAgent = useVexStore((s) => s.setFocusedAgent);
  const toggleMaximizeAgent = useVexStore((s) => s.toggleMaximizeAgent);
  const notify = useVexStore((s) => s.notify);

  const [diffStats, setDiffStats] = useState<GitDiffStats | null>(null);
  const [changedFiles, setChangedFiles] = useState<Array<[string, string]>>([]);
  const [isFilesMenuOpen, setIsFilesMenuOpen] = useState(false);

  useEffect(() => {
    let cancelled = false;
    const poll = async () => {
      try {
        const stats = await ipc.getGitDiffStats({ cwd: agent.cwd });
        if (!cancelled) setDiffStats(stats);
      } catch {
        // Ignore transient git read errors
      }
    };
    poll();
    const timer = window.setInterval(poll, 4000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [agent.cwd]);

  const handleToggleFilesMenu = async () => {
    if (isFilesMenuOpen) {
      setIsFilesMenuOpen(false);
      return;
    }
    try {
      const statusMap = await ipc.getGitStatus({ path: agent.cwd });
      setChangedFiles(Object.entries(statusMap));
    } catch {
      setChangedFiles([]);
    }
    setIsFilesMenuOpen(true);
  };

  const isFocused = focusedAgentId === agent.sessionId;
  const isMaximized = maximizedAgentId === agent.sessionId;
  const isWaiting = agent.status === "waiting_input";
  const statusInfo = STATUS_BADGE[agent.status];

  return (
    <div
      className={`flex h-full min-h-[280px] flex-col overflow-hidden rounded-lg border bg-[#09090b] transition-colors ${
        isWaiting
          ? "border-amber-500/60 ring-1 ring-amber-500/20"
          : isFocused
            ? "border-indigo-500/60 ring-1 ring-indigo-500/20"
            : "border-[#27272a] hover:border-zinc-700"
      }`}
    >
      {/* Card Header */}
      <div
        onMouseDown={() => setFocusedAgent(agent.sessionId)}
        className="flex h-9 shrink-0 items-center justify-between border-b border-[#27272a] bg-zinc-950/90 px-3 select-none"
      >
        <div className="flex min-w-0 items-center gap-2">
          <span
            className={`h-2 w-2 shrink-0 rounded-full ${statusInfo.dotClass}`}
            title={`Status: ${statusInfo.label}`}
          />
          <span className="truncate text-xs font-medium text-zinc-100">
            {agent.name}
          </span>

          {statusInfo.pillClass && (
            <span
              className={`hidden shrink-0 rounded border px-1.5 py-0.5 text-[10px] font-medium sm:inline-flex ${statusInfo.pillClass}`}
            >
              {agent.status === "waiting_input" ? "needs input" : "idle"}
            </span>
          )}

          <span className="inline-flex shrink-0 items-center gap-1 rounded border border-[#27272a] bg-zinc-900 px-1.5 py-0.5 text-[10px] font-medium text-zinc-400">
            <FolderGit2 className="h-2.5 w-2.5 text-indigo-400" />
            {agent.repoName}
          </span>

          {agent.worktreeBranch && (
            <span
              title={`Isolated worktree: ${agent.worktreePath}`}
              className="hidden max-w-[140px] items-center gap-1 truncate rounded border border-indigo-500/30 bg-indigo-500/10 px-1.5 py-0.5 font-mono text-[10px] text-indigo-300 sm:inline-flex"
            >
              <GitBranch className="h-2.5 w-2.5 shrink-0" />
              <span className="truncate">{agent.worktreeBranch}</span>
            </span>
          )}

          {agent.shellCmd && (
            <span className="hidden items-center gap-1 rounded bg-zinc-900/70 px-1.5 py-0.5 font-mono text-[10px] text-zinc-500 md:inline-flex">
              <Terminal className="h-2.5 w-2.5" />
              {agent.shellCmd}
            </span>
          )}

          {diffStats && diffStats.filesChanged > 0 && (
            <div className="relative">
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  handleToggleFilesMenu();
                }}
                title={`${diffStats.filesChanged} changed file(s) — click to inspect`}
                className="inline-flex items-center gap-1 rounded border border-amber-500/30 bg-amber-500/10 px-1.5 py-0.5 font-mono text-[10px] text-amber-300 hover:bg-amber-500/20"
              >
                <FileDiff className="h-2.5 w-2.5" />
                <span>{diffStats.filesChanged}f</span>
                {(diffStats.insertions > 0 || diffStats.deletions > 0) && (
                  <span className="hidden sm:inline">
                    <span className="text-emerald-300">
                      +{diffStats.insertions}
                    </span>{" "}
                    <span className="text-rose-300">
                      -{diffStats.deletions}
                    </span>
                  </span>
                )}
              </button>

              {isFilesMenuOpen && (
                <div
                  onMouseDown={(e) => e.stopPropagation()}
                  className="absolute top-7 left-0 z-30 w-64 rounded-md border border-[#27272a] bg-zinc-950 p-1.5 shadow-2xl"
                >
                  <div className="mb-1 flex items-center justify-between px-2 py-0.5 text-[10px] font-semibold tracking-wider text-zinc-500 uppercase">
                    <span>Changed in {agent.name}</span>
                    <button
                      type="button"
                      onClick={() => setIsFilesMenuOpen(false)}
                      className="text-zinc-500 hover:text-zinc-200"
                    >
                      <X className="h-3 w-3" />
                    </button>
                  </div>
                  <div className="max-h-48 space-y-0.5 overflow-y-auto">
                    {changedFiles.length === 0 ? (
                      <div className="px-2 py-2 text-[11px] text-zinc-500">
                        No modified files
                      </div>
                    ) : (
                      changedFiles.map(([filePath, status]) => (
                        <button
                          key={filePath}
                          type="button"
                          onClick={() => {
                            onSelectFile(agent.cwd, filePath);
                            setIsFilesMenuOpen(false);
                          }}
                          className="flex w-full items-center justify-between gap-2 rounded px-2 py-1 text-left font-mono text-[11px] text-zinc-300 hover:bg-zinc-900 hover:text-zinc-100"
                        >
                          <span className="truncate">{filePath}</span>
                          <span className="shrink-0 text-[10px] text-amber-400">
                            {status}
                          </span>
                        </button>
                      ))
                    )}
                  </div>
                </div>
              )}
            </div>
          )}
        </div>

        <div className="flex shrink-0 items-center gap-1">
          {shortcutIndex !== undefined && shortcutIndex <= 9 && (
            <span
              title={`Focus with ⌘${shortcutIndex}`}
              className="hidden rounded border border-[#27272a] bg-zinc-900/80 px-1.5 py-0.5 font-mono text-[10px] text-zinc-500 sm:inline-block"
            >
              ⌘{shortcutIndex}
            </span>
          )}
          <button
            type="button"
            onClick={async (e) => {
              e.stopPropagation();
              const text = readTerminalBuffer(agent.sessionId);
              if (!text) {
                notify("info", "Terminal buffer is empty");
                return;
              }
              try {
                await navigator.clipboard.writeText(text);
                notify("success", `Copied clean log from ${agent.name}`);
              } catch {
                notify("error", "Clipboard write permission denied");
              }
            }}
            title="Copy clean terminal output"
            className="rounded p-1 text-zinc-500 transition-colors hover:bg-zinc-800 hover:text-zinc-200"
          >
            <Copy className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              setFocusedAgent(agent.sessionId);
              onOpenSnippets(agent.sessionId);
            }}
            title="Prompt Snippets (⌘K)"
            className="rounded p-1 text-zinc-500 transition-colors hover:bg-zinc-800 hover:text-amber-300"
          >
            <Zap className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              toggleMaximizeAgent(agent.sessionId);
            }}
            title={isMaximized ? "Restore grid" : "Maximize pane"}
            className="rounded p-1 text-zinc-500 transition-colors hover:bg-zinc-800 hover:text-zinc-200"
          >
            {isMaximized ? (
              <Minimize2 className="h-3.5 w-3.5" />
            ) : (
              <Maximize2 className="h-3.5 w-3.5" />
            )}
          </button>

          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onRequestClose(agent);
            }}
            title="Kill agent session (⌘W)"
            className="rounded p-1 text-zinc-500 transition-colors hover:bg-rose-500/15 hover:text-rose-400"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Embedded xterm.js PTY */}
      <div className="min-h-0 flex-1">
        <TerminalPane
          sessionId={agent.sessionId}
          cwd={agent.cwd}
          shellCmd={agent.shellCmd}
          initialPrompt={agent.initialPrompt}
          isFocused={isFocused}
          onFocus={() => setFocusedAgent(agent.sessionId)}
        />
      </div>
    </div>
  );
}
