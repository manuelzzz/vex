import { useEffect, useState } from "react";
import {
  FolderGit2,
  FolderTree,
  GitBranch,
  Plus,
  RefreshCw,
  Trash2,
  Layers,
  Terminal,
} from "lucide-react";
import { useVexStore } from "../store/useVexStore";
import { FileTree } from "./FileTree";
import { ProviderUsagePanel } from "./ProviderUsagePanel";

interface SidebarProps {
  onOpenAddRepo: () => void;
  onQuickSpawn: (repoId: string) => void;
  onSelectFile: (repoPath: string, relativePath: string) => void;
}

type SidebarTab = "repos" | "files";

export function Sidebar({
  onOpenAddRepo,
  onQuickSpawn,
  onSelectFile,
}: SidebarProps) {
  const repos = useVexStore((s) => s.repos);
  const selectedRepoId = useVexStore((s) => s.selectedRepoId);
  const agents = useVexStore((s) => s.agents);
  const selectRepo = useVexStore((s) => s.selectRepo);
  const refreshRepoBranch = useVexStore((s) => s.refreshRepoBranch);
  const removeRepo = useVexStore((s) => s.removeRepo);

  const [activeTab, setActiveTab] = useState<SidebarTab>("repos");

  const selectedRepo = repos.find((r) => r.id === selectedRepoId) ?? null;

  useEffect(() => {
    if (!selectedRepo && activeTab === "files") {
      setActiveTab("repos");
    }
  }, [selectedRepo, activeTab]);

  const countAgentsForRepo = (repoId: string) =>
    agents.filter(
      (a) =>
        a.repoId === repoId && a.status !== "exited" && a.status !== "error"
    ).length;

  const hasWaitingForRepo = (repoId: string) =>
    agents.some(
      (a) => a.repoId === repoId && a.status === "waiting_input"
    );

  return (
    <aside className="flex h-full w-64 shrink-0 flex-col border-r border-[#27272a] bg-[#09090b] select-none">
      {/* Sidebar Header */}
      <div className="flex items-center justify-between border-b border-[#27272a] px-3 py-2.5">
        <div className="flex items-center gap-1 rounded-md border border-[#27272a] bg-zinc-950 p-0.5">
          <button
            type="button"
            onClick={() => setActiveTab("repos")}
            className={`inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px] font-medium transition-colors ${
              activeTab === "repos"
                ? "bg-zinc-800 text-zinc-100"
                : "text-zinc-500 hover:text-zinc-300"
            }`}
          >
            <FolderGit2 className="h-3 w-3" />
            Repos
          </button>
          <button
            type="button"
            onClick={() => selectedRepo && setActiveTab("files")}
            disabled={!selectedRepo}
            title={
              selectedRepo
                ? `Explore files in ${selectedRepo.name}`
                : "Select a repository first"
            }
            className={`inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px] font-medium transition-colors disabled:cursor-not-allowed disabled:opacity-40 ${
              activeTab === "files"
                ? "bg-zinc-800 text-zinc-100"
                : "text-zinc-500 hover:text-zinc-300"
            }`}
          >
            <FolderTree className="h-3 w-3" />
            Files
          </button>
        </div>

        <button
          type="button"
          onClick={onOpenAddRepo}
          className="inline-flex items-center gap-1 rounded border border-[#27272a] bg-zinc-900 px-2 py-1 text-[11px] font-medium text-zinc-200 transition-colors hover:border-zinc-600 hover:bg-zinc-800"
        >
          <Plus className="h-3 w-3" />
          Add
        </button>
      </div>

      {activeTab === "files" && selectedRepo ? (
        <div className="flex min-h-0 flex-1 flex-col">
          <div className="flex items-center justify-between border-b border-[#27272a] bg-zinc-950/60 px-3 py-1.5">
            <span className="truncate text-[11px] font-medium text-zinc-200">
              {selectedRepo.name}
            </span>
            <span className="inline-flex items-center gap-1 rounded bg-zinc-900 px-1.5 py-0.5 font-mono text-[10px] text-indigo-300">
              <GitBranch className="h-2.5 w-2.5" />
              {selectedRepo.branch}
            </span>
          </div>
          <div className="min-h-0 flex-1">
            <FileTree
              repoPath={selectedRepo.path}
              onSelectFile={(relPath) =>
                onSelectFile(selectedRepo.path, relPath)
              }
            />
          </div>
        </div>
      ) : (
        <>
          {/* Filter: All Workspaces */}
          <div className="p-2 pb-1">
            <button
              type="button"
              onClick={() => selectRepo(null)}
              className={`flex w-full items-center justify-between rounded-md px-2.5 py-1.5 text-xs transition-colors ${
                selectedRepoId === null
                  ? "bg-zinc-800/80 text-zinc-100"
                  : "text-zinc-400 hover:bg-zinc-900 hover:text-zinc-200"
              }`}
            >
              <span className="flex items-center gap-2">
                <Layers className="h-3.5 w-3.5 text-indigo-400" />
                All Workspaces
              </span>
              <span className="rounded bg-zinc-900 px-1.5 py-0.5 font-mono text-[10px] text-zinc-400">
                {agents.length}
              </span>
            </button>
          </div>

          {/* Repository List */}
          <div className="flex-1 overflow-y-auto p-2 pt-1">
            {repos.length === 0 ? (
              <div className="mt-4 rounded-lg border border-dashed border-[#27272a] p-4 text-center">
                <FolderGit2 className="mx-auto mb-2 h-5 w-5 text-zinc-600" />
                <p className="text-xs font-medium text-zinc-400">
                  No repositories yet
                </p>
                <p className="mt-1 text-[11px] text-zinc-600">
                  Add a local Git repo to start spawning parallel agents.
                </p>
                <button
                  type="button"
                  onClick={onOpenAddRepo}
                  className="mt-3 inline-flex items-center gap-1 rounded-md bg-indigo-600 px-2.5 py-1 text-xs font-medium text-white transition-colors hover:bg-indigo-500"
                >
                  <Plus className="h-3.5 w-3.5" />
                  Add Repo
                </button>
              </div>
            ) : (
              <div className="space-y-1">
                {repos.map((repo) => {
                  const isSelected = selectedRepoId === repo.id;
                  const activeCount = countAgentsForRepo(repo.id);

                  return (
                    <div
                      key={repo.id}
                      onClick={() =>
                        selectRepo(isSelected ? null : repo.id)
                      }
                      className={`group cursor-pointer rounded-md border px-2.5 py-2 transition-colors ${
                        isSelected
                          ? "border-indigo-500/50 bg-zinc-900/90"
                          : "border-transparent hover:border-[#27272a] hover:bg-zinc-900/50"
                      }`}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex min-w-0 items-center gap-2">
                          <FolderGit2 className="h-3.5 w-3.5 shrink-0 text-zinc-400" />
                          <span className="truncate text-xs font-medium text-zinc-100">
                            {repo.name}
                          </span>
                        </div>

                        {activeCount > 0 && (
                          <span
                            title={
                              hasWaitingForRepo(repo.id)
                                ? "An agent in this repo is waiting for input"
                                : `${activeCount} active`
                            }
                            className={`inline-flex h-4 min-w-[16px] items-center justify-center rounded-full px-1 font-mono text-[10px] font-medium ${
                              hasWaitingForRepo(repo.id)
                                ? "bg-amber-500/20 text-amber-300 animate-pulse"
                                : "bg-emerald-500/15 text-emerald-400"
                            }`}
                          >
                            {activeCount}
                          </span>
                        )}
                      </div>

                      <div className="mt-1.5 flex items-center justify-between gap-2">
                        <span className="inline-flex max-w-[130px] items-center gap-1 truncate rounded bg-zinc-950 px-1.5 py-0.5 font-mono text-[10px] text-zinc-400">
                          <GitBranch className="h-2.5 w-2.5 shrink-0 text-indigo-400" />
                          <span className="truncate">{repo.branch}</span>
                        </span>

                        <div className="flex items-center gap-0.5 opacity-0 transition-opacity group-hover:opacity-100">
                          <button
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation();
                              selectRepo(repo.id);
                              setActiveTab("files");
                            }}
                            title="Browse files"
                            className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
                          >
                            <FolderTree className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation();
                              onQuickSpawn(repo.id);
                            }}
                            title="Spawn agent in this repo"
                            className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-indigo-300"
                          >
                            <Terminal className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation();
                              refreshRepoBranch(repo.id);
                            }}
                            title="Refresh git branch"
                            className="rounded p-1 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
                          >
                            <RefreshCw className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation();
                              removeRepo(repo.id);
                            }}
                            title="Remove repo"
                            className="rounded p-1 text-zinc-400 hover:bg-rose-500/15 hover:text-rose-400"
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </>
      )}

      {/* AI Provider Usage */}
      <ProviderUsagePanel />

      {/* Footer hint */}
      <div className="border-t border-[#27272a] px-3 py-2 text-[10px] text-zinc-600">
        {repos.length} {repos.length === 1 ? "repository" : "repositories"} configured
      </div>
    </aside>
  );
}
