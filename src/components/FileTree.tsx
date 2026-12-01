import { useCallback, useEffect, useMemo, useState } from "react";
import {
  ChevronDown,
  ChevronRight,
  FileCode2,
  FileDiff,
  Folder,
  FolderOpen,
  RefreshCw,
  Search,
  X,
} from "lucide-react";
import { FileTreeNode, ipc } from "../lib/ipc";

export type { FileTreeNode };

interface FileTreeProps {
  repoPath: string;
  onSelectFile: (relativePath: string) => void;
}

const STATUS_BADGE_STYLES: Record<string, string> = {
  M: "text-amber-400 bg-amber-500/10 border-amber-500/30",
  U: "text-emerald-400 bg-emerald-500/10 border-emerald-500/30",
  A: "text-emerald-400 bg-emerald-500/10 border-emerald-500/30",
  D: "text-rose-400 bg-rose-500/10 border-rose-500/30",
  R: "text-sky-400 bg-sky-500/10 border-sky-500/30",
};

export function FileTree({ repoPath, onSelectFile }: FileTreeProps) {
  const [nodes, setNodes] = useState<FileTreeNode[]>([]);
  const [gitStatus, setGitStatus] = useState<Record<string, string>>({});
  const [expandedDirs, setExpandedDirs] = useState<Record<string, boolean>>({});
  const [searchQuery, setSearchQuery] = useState("");
  const [modifiedOnly, setModifiedOnly] = useState(false);
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const fetchTreeAndStatus = useCallback(
    async (silent = false) => {
      if (!repoPath) return;
      if (!silent) setIsLoading(true);
      try {
        const [treeData, statusData] = await Promise.all([
          ipc.getRepoTree({ path: repoPath }),
          ipc.getGitStatus({ path: repoPath }),
        ]);
        setNodes(treeData);
        setGitStatus(statusData);
        setError(null);
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      } finally {
        if (!silent) setIsLoading(false);
      }
    },
    [repoPath]
  );

  useEffect(() => {
    setExpandedDirs({});
    fetchTreeAndStatus(false);

    const interval = window.setInterval(() => {
      fetchTreeAndStatus(true);
    }, 3000);

    return () => window.clearInterval(interval);
  }, [fetchTreeAndStatus]);

  const modifiedDirPrefixes = useMemo(() => {
    const prefixes = new Set<string>();
    for (const filePath of Object.keys(gitStatus)) {
      const parts = filePath.split("/");
      for (let i = 1; i < parts.length; i++) {
        prefixes.add(parts.slice(0, i).join("/"));
      }
    }
    return prefixes;
  }, [gitStatus]);

  const changedCount = Object.keys(gitStatus).length;
  const normalizedQuery = searchQuery.trim().toLowerCase();

  const filteredNodes = useMemo(() => {
    if (!normalizedQuery && !modifiedOnly) return nodes;

    const filterList = (items: FileTreeNode[]): FileTreeNode[] => {
      const out: FileTreeNode[] = [];
      for (const node of items) {
        if (node.isDir) {
          const children = node.children ? filterList(node.children) : [];
          if (children.length > 0) {
            out.push({ ...node, children });
          }
        } else {
          const matchesQuery =
            !normalizedQuery ||
            node.path.toLowerCase().includes(normalizedQuery);
          const matchesModified = !modifiedOnly || Boolean(gitStatus[node.path]);
          if (matchesQuery && matchesModified) {
            out.push(node);
          }
        }
      }
      return out;
    };

    return filterList(nodes);
  }, [nodes, normalizedQuery, modifiedOnly, gitStatus]);

  const toggleDir = (dirPath: string) => {
    setExpandedDirs((prev) => ({ ...prev, [dirPath]: !prev[dirPath] }));
  };

  const renderNodes = (items: FileTreeNode[], depth = 0) => {
    const autoExpand = Boolean(normalizedQuery || modifiedOnly);
    return items.map((node) => {
      if (node.isDir) {
        const isExpanded = autoExpand || Boolean(expandedDirs[node.path]);
        const hasChanges = modifiedDirPrefixes.has(node.path);

        return (
          <div key={node.path}>
            <button
              type="button"
              onClick={() => toggleDir(node.path)}
              style={{ paddingLeft: `${8 + depth * 12}px` }}
              className="flex w-full items-center gap-1.5 rounded px-2 py-1 text-left text-xs text-zinc-300 transition-colors hover:bg-zinc-900/80 hover:text-zinc-100"
            >
              {isExpanded ? (
                <ChevronDown className="h-3 w-3 shrink-0 text-zinc-500" />
              ) : (
                <ChevronRight className="h-3 w-3 shrink-0 text-zinc-500" />
              )}
              {isExpanded ? (
                <FolderOpen className="h-3.5 w-3.5 shrink-0 text-indigo-400/80" />
              ) : (
                <Folder className="h-3.5 w-3.5 shrink-0 text-zinc-500" />
              )}
              <span className="min-w-0 flex-1 truncate">{node.name}</span>
              {hasChanges && (
                <span
                  className="h-1.5 w-1.5 shrink-0 rounded-full bg-amber-400/80"
                  title="Contains modified files"
                />
              )}
            </button>
            {isExpanded && node.children && node.children.length > 0 && (
              <div>{renderNodes(node.children, depth + 1)}</div>
            )}
          </div>
        );
      }

      const status = gitStatus[node.path];
      const badgeStyle = status
        ? STATUS_BADGE_STYLES[status] ??
          "text-zinc-400 bg-zinc-800 border-zinc-700"
        : "";

      return (
        <button
          key={node.path}
          type="button"
          onClick={() => onSelectFile(node.path)}
          style={{ paddingLeft: `${22 + depth * 12}px` }}
          className="flex w-full items-center gap-1.5 rounded px-2 py-1 text-left text-xs text-zinc-400 transition-colors hover:bg-zinc-900 hover:text-zinc-100"
          title={node.path}
        >
          <FileCode2 className="h-3.5 w-3.5 shrink-0 text-zinc-500" />
          <span
            className={`min-w-0 flex-1 truncate ${
              status === "D"
                ? "line-through text-rose-400/80"
                : status
                  ? "text-zinc-200"
                  : ""
            }`}
          >
            {node.name}
          </span>
          {status && (
            <span
              className={`shrink-0 rounded border px-1 py-0 font-mono text-[9px] font-semibold leading-tight ${badgeStyle}`}
            >
              {status}
            </span>
          )}
        </button>
      );
    });
  };

  return (
    <div className="flex h-full flex-col">
      <div className="flex items-center justify-between border-b border-[#27272a] px-3 py-1.5">
        <span className="text-[10px] font-medium text-zinc-500">
          {changedCount > 0
            ? `${changedCount} ${changedCount === 1 ? "change" : "changes"}`
            : "Clean working tree"}
        </span>
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => setModifiedOnly((v) => !v)}
            title="Show only modified files"
            className={`inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-medium transition-colors ${
              modifiedOnly
                ? "bg-amber-500/20 text-amber-300"
                : "text-zinc-500 hover:bg-zinc-800 hover:text-zinc-200"
            }`}
          >
            <FileDiff className="h-3 w-3" />
            <span>Modified</span>
          </button>
          <button
            type="button"
            onClick={() => fetchTreeAndStatus(false)}
            title="Refresh file tree"
            className="rounded p-1 text-zinc-500 transition-colors hover:bg-zinc-800 hover:text-zinc-200"
          >
            <RefreshCw className={`h-3 w-3 ${isLoading ? "animate-spin" : ""}`} />
          </button>
        </div>
      </div>

      {/* Quick file filter */}
      <div className="border-b border-[#27272a] px-2 py-1.5">
        <div className="flex items-center gap-1.5 rounded border border-[#27272a] bg-zinc-950 px-2 py-1">
          <Search className="h-3 w-3 shrink-0 text-zinc-500" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Filter files..."
            className="min-w-0 flex-1 bg-transparent text-[11px] text-zinc-200 placeholder:text-zinc-600 focus:outline-none"
          />
          {searchQuery && (
            <button
              type="button"
              onClick={() => setSearchQuery("")}
              className="text-zinc-500 hover:text-zinc-200"
            >
              <X className="h-3 w-3" />
            </button>
          )}
        </div>
      </div>

      <div className="flex-1 overflow-y-auto p-1.5">
        {error ? (
          <div className="rounded border border-rose-500/30 bg-rose-500/10 p-2 text-[11px] text-rose-300">
            {error}
          </div>
        ) : filteredNodes.length === 0 ? (
          <div className="px-2 py-4 text-center text-[11px] text-zinc-600">
            {isLoading ? "Loading files..." : "No matching files"}
          </div>
        ) : (
          <div className="space-y-0.5">{renderNodes(filteredNodes)}</div>
        )}
      </div>
    </div>
  );
}
