import { useState, useEffect, FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { GitBranch, Sparkles, Terminal, X } from "lucide-react";
import { useVexStore } from "../store/useVexStore";

interface WorktreeInfo {
  worktreePath: string;
  branchName: string;
}

interface SpawnAgentModalProps {
  isOpen: boolean;
  defaultRepoId?: string | null;
  onClose: () => void;
}

type PresetId = "claude" | "gemini" | "agy" | "aider" | "custom" | "shell";

interface AgentPreset {
  id: PresetId;
  label: string;
  cmd: string;
  description: string;
}

const AGENT_PRESETS: AgentPreset[] = [
  {
    id: "claude",
    label: "Claude Code",
    cmd: "claude",
    description: "Anthropic Claude Code CLI",
  },
  {
    id: "gemini",
    label: "Gemini CLI",
    cmd: "gemini",
    description: "Google Gemini CLI",
  },
  {
    id: "agy",
    label: "Antigravity",
    cmd: "agy",
    description: "Google Antigravity CLI",
  },
  {
    id: "aider",
    label: "Aider",
    cmd: "aider",
    description: "AI pair programming in your terminal",
  },
  {
    id: "custom",
    label: "Custom Command",
    cmd: "",
    description: "Run any custom CLI or script",
  },
  {
    id: "shell",
    label: "Plain Shell",
    cmd: "",
    description: "Clean interactive login shell",
  },
];

export function SpawnAgentModal({
  isOpen,
  defaultRepoId,
  onClose,
}: SpawnAgentModalProps) {
  const repos = useVexStore((s) => s.repos);
  const agents = useVexStore((s) => s.agents);
  const spawnAgent = useVexStore((s) => s.spawnAgent);

  const [repoId, setRepoId] = useState("");
  const [presetId, setPresetId] = useState<PresetId>("claude");
  const [name, setName] = useState("");
  const [customCmd, setCustomCmd] = useState("");
  const [initialPrompt, setInitialPrompt] = useState("");
  const [isolateWorktree, setIsolateWorktree] = useState(false);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (isOpen) {
      const initialRepo =
        (defaultRepoId && repos.find((r) => r.id === defaultRepoId)?.id) ||
        repos[0]?.id ||
        "";
      setRepoId(initialRepo);
      setPresetId("claude");
      setName(`Agent #${agents.length + 1}`);
      setCustomCmd("");
      setInitialPrompt("");
      setIsolateWorktree(false);
      setIsSubmitting(false);
      setError(null);
    }
  }, [isOpen, defaultRepoId, repos, agents.length]);

  if (!isOpen) return null;

  const selectedPreset =
    AGENT_PRESETS.find((p) => p.id === presetId) ?? AGENT_PRESETS[0];

  const resolvedShellCmd =
    presetId === "custom"
      ? customCmd.trim()
      : presetId === "shell"
        ? ""
        : selectedPreset.cmd;

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!repoId || isSubmitting) return;
    if (presetId === "custom" && !customCmd.trim()) return;

    const repo = repos.find((r) => r.id === repoId);
    if (!repo) return;

    const sessionId = crypto.randomUUID();
    setError(null);

    if (isolateWorktree) {
      setIsSubmitting(true);
      try {
        const info = await invoke<WorktreeInfo>("create_git_worktree", {
          repoPath: repo.path,
          sessionId,
          taskName: name || `agent-${agents.length + 1}`,
        });

        spawnAgent({
          sessionId,
          name,
          repoId,
          cwd: info.worktreePath,
          shellCmd: resolvedShellCmd,
          provider: presetId,
          initialPrompt,
          worktreePath: info.worktreePath,
          worktreeBranch: info.branchName,
        });
        onClose();
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      } finally {
        setIsSubmitting(false);
      }
      return;
    }

    spawnAgent({
      sessionId,
      name,
      repoId,
      shellCmd: resolvedShellCmd,
      provider: presetId,
      initialPrompt,
    });
    onClose();
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-xs"
      onClick={onClose}
    >
      <div
        className="w-full max-w-lg rounded-lg border border-[#27272a] bg-zinc-950 p-5 shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-4 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Terminal className="h-4 w-4 text-indigo-400" />
            <h2 className="text-sm font-semibold text-zinc-100">
              Spawn Agent Session
            </h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-zinc-500 hover:bg-zinc-900 hover:text-zinc-200"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="space-y-4">
          {/* Target Repository */}
          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-400">
              Target Repository
            </label>
            <select
              value={repoId}
              onChange={(e) => setRepoId(e.target.value)}
              className="w-full rounded-md border border-[#27272a] bg-[#09090b] px-3 py-1.5 text-xs text-zinc-100 focus:border-indigo-500 focus:outline-none"
            >
              {repos.map((r) => (
                <option key={r.id} value={r.id}>
                  {r.name} ({r.branch}) — {r.path}
                </option>
              ))}
            </select>
          </div>

          {/* Agent Preset */}
          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-400">
              Agent Preset
            </label>
            <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-3">
              {AGENT_PRESETS.map((preset) => {
                const isSelected = presetId === preset.id;
                return (
                  <button
                    key={preset.id}
                    type="button"
                    onClick={() => setPresetId(preset.id)}
                    title={preset.description}
                    className={`flex flex-col items-start rounded-md border px-2.5 py-2 text-left transition-colors ${
                      isSelected
                        ? "border-indigo-500/70 bg-indigo-500/15 text-indigo-200"
                        : "border-[#27272a] bg-[#09090b] text-zinc-400 hover:border-zinc-700 hover:text-zinc-200"
                    }`}
                  >
                    <span className="text-xs font-medium">{preset.label}</span>
                    <span className="mt-0.5 font-mono text-[10px] text-zinc-500">
                      {preset.cmd || (preset.id === "custom" ? "custom" : "zsh/bash")}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Custom Command input when Custom preset is selected */}
          {presetId === "custom" && (
            <div>
              <label className="mb-1.5 block text-xs font-medium text-zinc-400">
                Custom Command
              </label>
              <input
                type="text"
                value={customCmd}
                onChange={(e) => setCustomCmd(e.target.value)}
                placeholder="e.g. codex, opencode, npm run dev"
                required
                className="w-full rounded-md border border-[#27272a] bg-[#09090b] px-3 py-1.5 font-mono text-xs text-zinc-100 placeholder:text-zinc-600 focus:border-indigo-500 focus:outline-none"
              />
            </div>
          )}

          {/* Task Name / Label */}
          <div>
            <label className="mb-1.5 block text-xs font-medium text-zinc-400">
              Task Name / Label
            </label>
            <input
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g. Auth Refactor"
              autoFocus
              className="w-full rounded-md border border-[#27272a] bg-[#09090b] px-3 py-1.5 text-xs text-zinc-100 placeholder:text-zinc-600 focus:border-indigo-500 focus:outline-none"
            />
          </div>

          {/* Optional Initial Prompt / Command */}
          <div>
            <label className="mb-1.5 flex items-center gap-1.5 text-xs font-medium text-zinc-400">
              <Sparkles className="h-3 w-3 text-indigo-400" />
              Initial Prompt / Command{" "}
              <span className="text-zinc-600">(optional)</span>
            </label>
            <textarea
              value={initialPrompt}
              onChange={(e) => setInitialPrompt(e.target.value)}
              rows={3}
              placeholder={
                presetId === "shell"
                  ? "Optional command to run after shell starts (e.g. git status)"
                  : "Optional prompt injected into the agent after startup (e.g. Refactor auth middleware and add unit tests)"
              }
              className="w-full resize-none rounded-md border border-[#27272a] bg-[#09090b] px-3 py-2 text-xs text-zinc-100 placeholder:text-zinc-600 focus:border-indigo-500 focus:outline-none"
            />
          </div>

          {/* Isolate in Git Worktree toggle */}
          <label className="flex cursor-pointer items-center justify-between rounded-md border border-[#27272a] bg-[#09090b] px-3 py-2 transition-colors hover:border-zinc-700">
            <div className="flex items-center gap-2.5">
              <GitBranch className="h-3.5 w-3.5 text-indigo-400" />
              <div>
                <div className="text-xs font-medium text-zinc-200">
                  Isolate in Git Worktree
                </div>
                <div className="text-[11px] text-zinc-500">
                  Runs agent in{" "}
                  <span className="font-mono">.vex/worktrees/</span> on a
                  dedicated branch
                </div>
              </div>
            </div>
            <input
              type="checkbox"
              checked={isolateWorktree}
              onChange={(e) => setIsolateWorktree(e.target.checked)}
              className="h-4 w-4 rounded border-[#27272a] bg-zinc-900 accent-indigo-600"
            />
          </label>

          {error && (
            <div className="rounded-md border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-xs text-rose-300">
              {error}
            </div>
          )}

          <div className="flex justify-end gap-2 pt-1">
            <button
              type="button"
              onClick={onClose}
              className="rounded-md border border-[#27272a] px-3 py-1.5 text-xs text-zinc-300 hover:bg-zinc-900"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={
                isSubmitting ||
                !repoId ||
                (presetId === "custom" && !customCmd.trim())
              }
              className="rounded-md bg-indigo-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-indigo-500 disabled:opacity-40"
            >
              {isSubmitting ? "Creating Worktree..." : "Spawn Agent"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
