import { AlertTriangle, GitBranch, GitMerge, Trash2, X } from "lucide-react";
import { AgentSession } from "../store/useVexStore";

interface CloseAgentModalProps {
  agent: AgentSession | null;
  onCancel: () => void;
  onConfirm: (options: {
    removeWorktree: boolean;
    deleteBranch: boolean;
    mergeWorktree?: boolean;
  }) => void;
}

export function CloseAgentModal({
  agent,
  onCancel,
  onConfirm,
}: CloseAgentModalProps) {
  if (!agent) return null;

  const hasWorktree = Boolean(agent.worktreePath);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-xs"
      onClick={onCancel}
    >
      <div
        className="w-full max-w-md rounded-lg border border-[#27272a] bg-zinc-950 p-5 shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-3 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <AlertTriangle className="h-4 w-4 text-amber-400" />
            <h2 className="text-sm font-semibold text-zinc-100">
              {hasWorktree ? "Close Agent & Worktree" : "Close Running Agent?"}
            </h2>
          </div>
          <button
            type="button"
            onClick={onCancel}
            className="rounded p-1 text-zinc-500 hover:bg-zinc-900 hover:text-zinc-200"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <p className="text-xs leading-relaxed text-zinc-400">
          Closing <strong className="text-zinc-200">{agent.name}</strong> will
          terminate its PTY session.
        </p>

        {hasWorktree && (
          <div className="mt-3 rounded-md border border-[#27272a] bg-[#09090b] p-3">
            <div className="flex items-center gap-1.5 text-xs font-medium text-indigo-300">
              <GitBranch className="h-3.5 w-3.5" />
              <span className="font-mono">{agent.worktreeBranch}</span>
            </div>
            <p className="mt-1 truncate font-mono text-[11px] text-zinc-500">
              {agent.worktreePath}
            </p>
            <p className="mt-2 text-[11px] text-zinc-400">
              Do you want to remove the isolated worktree directory or keep it
              for later merge?
            </p>
          </div>
        )}

        <div className="mt-4 flex flex-wrap justify-end gap-2">
          <button
            type="button"
            onClick={onCancel}
            className="rounded-md border border-[#27272a] px-3 py-1.5 text-xs text-zinc-300 hover:bg-zinc-900"
          >
            Cancel
          </button>

          {hasWorktree ? (
            <>
              <button
                type="button"
                onClick={() =>
                  onConfirm({ removeWorktree: false, deleteBranch: false })
                }
                className="rounded-md border border-indigo-500/40 bg-indigo-500/15 px-3 py-1.5 text-xs font-medium text-indigo-200 hover:bg-indigo-500/25"
              >
                Keep Worktree
              </button>
              <button
                type="button"
                onClick={() =>
                  onConfirm({
                    removeWorktree: true,
                    deleteBranch: true,
                    mergeWorktree: true,
                  })
                }
                title="Merge committed branch changes into main repo and remove worktree"
                className="inline-flex items-center gap-1.5 rounded-md bg-emerald-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-emerald-500"
              >
                <GitMerge className="h-3.5 w-3.5" />
                Merge &amp; Cleanup
              </button>
              <button
                type="button"
                onClick={() =>
                  onConfirm({ removeWorktree: true, deleteBranch: false })
                }
                className="inline-flex items-center gap-1.5 rounded-md bg-rose-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-rose-500"
              >
                <Trash2 className="h-3.5 w-3.5" />
                Remove
              </button>
            </>
          ) : (
            <button
              type="button"
              onClick={() =>
                onConfirm({ removeWorktree: false, deleteBranch: false })
              }
              autoFocus
              className="rounded-md bg-rose-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-rose-500"
            >
              Kill Session
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
