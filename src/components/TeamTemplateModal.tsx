import { FormEvent, useEffect, useState } from "react";
import { GitBranch, Play, Plus, Trash2, Users, X } from "lucide-react";
import { ipc } from "../lib/ipc";
import {
  ProviderId,
  TeamTemplate,
  TeamTemplateMember,
  useVexStore,
} from "../store/useVexStore";

interface TeamTemplateModalProps {
  isOpen: boolean;
  defaultRepoId?: string | null;
  onClose: () => void;
}

export function TeamTemplateModal({
  isOpen,
  defaultRepoId,
  onClose,
}: TeamTemplateModalProps) {
  const repos = useVexStore((s) => s.repos);
  const teamTemplates = useVexStore((s) => s.teamTemplates);
  const addTeamTemplate = useVexStore((s) => s.addTeamTemplate);
  const deleteTeamTemplate = useVexStore((s) => s.deleteTeamTemplate);
  const spawnAgent = useVexStore((s) => s.spawnAgent);
  const notify = useVexStore((s) => s.notify);

  const [repoId, setRepoId] = useState("");
  const [isLaunching, setIsLaunching] = useState<string | null>(null);
  const [isCreating, setIsCreating] = useState(false);
  const [title, setTitle] = useState("");
  const [membersText, setMembersText] = useState(
    "Architect:claude:worktree\nReviewer:gemini:direct"
  );

  useEffect(() => {
    if (isOpen) {
      setRepoId(
        (defaultRepoId && repos.find((r) => r.id === defaultRepoId)?.id) ||
          repos[0]?.id ||
          ""
      );
      setIsCreating(false);
    }
  }, [isOpen, defaultRepoId, repos]);

  if (!isOpen) return null;

  const handleLaunch = async (template: TeamTemplate) => {
    const repo = repos.find((r) => r.id === repoId);
    if (!repo || isLaunching) return;

    setIsLaunching(template.id);
    let spawned = 0;

    for (const member of template.members) {
      const sessionId = crypto.randomUUID();
      if (member.isolateWorktree) {
        try {
          const wt = await ipc.createGitWorktree({
            repoPath: repo.path,
            sessionId,
            taskName: member.name,
          });
          spawnAgent({
            sessionId,
            name: member.name,
            repoId: repo.id,
            cwd: wt.worktreePath,
            shellCmd: member.shellCmd,
            provider: member.provider,
            initialPrompt: member.initialPrompt,
            worktreePath: wt.worktreePath,
            worktreeBranch: wt.branchName,
          });
          spawned++;
        } catch (err) {
          const msg = err instanceof Error ? err.message : String(err);
          notify("error", `Worktree failed for ${member.name}: ${msg}`);
        }
      } else {
        spawnAgent({
          sessionId,
          name: member.name,
          repoId: repo.id,
          shellCmd: member.shellCmd,
          provider: member.provider,
          initialPrompt: member.initialPrompt,
        });
        spawned++;
      }
    }

    setIsLaunching(null);
    if (spawned > 0) {
      notify("success", `Launched "${template.title}" (${spawned} agents)`);
      onClose();
    }
  };

  const handleCreate = (e: FormEvent) => {
    e.preventDefault();
    if (!title.trim()) return;

    const members: TeamTemplateMember[] = membersText
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean)
      .map((line) => {
        const [rawName, rawCmd = "", rawMode = "direct"] = line.split(":");
        const cmd = rawCmd.trim();
        const provider: ProviderId | "shell" =
          cmd === "claude" ||
          cmd === "gemini" ||
          cmd === "agy" ||
          cmd === "aider"
            ? cmd
            : cmd
              ? "custom"
              : "shell";
        return {
          name: rawName.trim() || "Agent",
          shellCmd: cmd,
          provider,
          isolateWorktree: rawMode.trim().toLowerCase() === "worktree",
        };
      });

    if (members.length === 0) return;
    addTeamTemplate(title, members);
    setTitle("");
    setIsCreating(false);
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
            <Users className="h-4 w-4 text-indigo-400" />
            <h2 className="text-sm font-semibold text-zinc-100">
              Team Templates (Multi-Agent Launchers)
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

        <div className="mb-4">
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
                {r.name} ({r.branch})
              </option>
            ))}
          </select>
        </div>

        {isCreating && (
          <form
            onSubmit={handleCreate}
            className="mb-4 space-y-2.5 rounded-md border border-[#27272a] bg-[#09090b] p-3"
          >
            <input
              type="text"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="Template name (e.g. Backend + Tests)"
              required
              className="w-full rounded border border-[#27272a] bg-zinc-950 px-2.5 py-1.5 text-xs text-zinc-100 placeholder:text-zinc-600 focus:border-indigo-500 focus:outline-none"
            />
            <div>
              <textarea
                value={membersText}
                onChange={(e) => setMembersText(e.target.value)}
                rows={3}
                className="w-full resize-none rounded border border-[#27272a] bg-zinc-950 px-2.5 py-1.5 font-mono text-[11px] text-zinc-200 focus:border-indigo-500 focus:outline-none"
              />
              <p className="mt-1 text-[10px] text-zinc-500">
                One per line: <code>Label:command:worktree|direct</code> (leave
                command empty for plain shell)
              </p>
            </div>
            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setIsCreating(false)}
                className="rounded border border-[#27272a] px-2.5 py-1 text-[11px] text-zinc-400 hover:text-zinc-200"
              >
                Cancel
              </button>
              <button
                type="submit"
                className="rounded bg-indigo-600 px-2.5 py-1 text-[11px] font-medium text-white hover:bg-indigo-500"
              >
                Save Template
              </button>
            </div>
          </form>
        )}

        <div className="space-y-2">
          {teamTemplates.map((tpl) => (
            <div
              key={tpl.id}
              className="flex items-center justify-between gap-3 rounded-md border border-[#27272a] bg-[#09090b] p-3"
            >
              <div className="min-w-0 flex-1">
                <div className="text-xs font-semibold text-zinc-100">
                  {tpl.title}
                </div>
                <div className="mt-1 flex flex-wrap gap-1.5">
                  {tpl.members.map((m, idx) => (
                    <span
                      key={idx}
                      className="inline-flex items-center gap-1 rounded border border-[#27272a] bg-zinc-900 px-1.5 py-0.5 font-mono text-[10px] text-zinc-300"
                    >
                      {m.name} ({m.shellCmd || "shell"})
                      {m.isolateWorktree && (
                        <GitBranch className="h-2.5 w-2.5 text-indigo-400" />
                      )}
                    </span>
                  ))}
                </div>
              </div>

              <div className="flex shrink-0 items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => handleLaunch(tpl)}
                  disabled={!repoId || Boolean(isLaunching)}
                  className="inline-flex items-center gap-1 rounded-md bg-indigo-600 px-2.5 py-1.5 text-xs font-medium text-white hover:bg-indigo-500 disabled:opacity-40"
                >
                  <Play className="h-3 w-3" />
                  {isLaunching === tpl.id ? "Launching..." : "Launch"}
                </button>
                <button
                  type="button"
                  onClick={() => deleteTeamTemplate(tpl.id)}
                  title="Delete template"
                  className="rounded p-1.5 text-zinc-500 hover:bg-rose-500/15 hover:text-rose-400"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          ))}
        </div>

        <div className="mt-4 flex items-center justify-between pt-1">
          <button
            type="button"
            onClick={() => setIsCreating((v) => !v)}
            className="inline-flex items-center gap-1 rounded border border-[#27272a] bg-zinc-900 px-2.5 py-1 text-xs text-zinc-200 hover:bg-zinc-800"
          >
            <Plus className="h-3.5 w-3.5" />
            New Template
          </button>
          <button
            type="button"
            onClick={onClose}
            className="rounded-md border border-[#27272a] px-3 py-1.5 text-xs text-zinc-300 hover:bg-zinc-900"
          >
            Close
          </button>
        </div>
      </div>
    </div>
  );
}
