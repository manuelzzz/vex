import {
  FolderGit2,
  GitBranch,
  Maximize2,
  Minimize2,
  Terminal,
  X,
  Zap,
} from "lucide-react";
import { AgentSession, useVexStore } from "../store/useVexStore";
import { TerminalPane } from "./TerminalPane";

interface AgentCardProps {
  agent: AgentSession;
  shortcutIndex?: number;
  onOpenSnippets: (sessionId: string) => void;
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
  onRequestClose,
}: AgentCardProps) {
  const focusedAgentId = useVexStore((s) => s.focusedAgentId);
  const maximizedAgentId = useVexStore((s) => s.maximizedAgentId);
  const setFocusedAgent = useVexStore((s) => s.setFocusedAgent);
  const toggleMaximizeAgent = useVexStore((s) => s.toggleMaximizeAgent);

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
