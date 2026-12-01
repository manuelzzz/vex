import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Code2,
  Eye,
  FileCode2,
  GitCompare,
  Maximize2,
  Minimize2,
  RefreshCw,
  X,
} from "lucide-react";
import { CodeHighlighter } from "./CodeHighlighter";
import { MarkdownRenderer } from "./MarkdownRenderer";

interface FilePreviewData {
  content: string;
  diff: string;
  isBinary: boolean;
  truncated: boolean;
}

interface FilePreviewPaneProps {
  repoPath: string;
  relativePath: string;
  isExpanded: boolean;
  onToggleExpand: () => void;
  onClose: () => void;
}

type PreviewTab = "preview" | "raw" | "diff";

function isMarkdownFile(path: string): boolean {
  const lower = path.toLowerCase();
  return (
    lower.endsWith(".md") ||
    lower.endsWith(".mdx") ||
    lower.endsWith(".markdown")
  );
}

export function FilePreviewPane({
  repoPath,
  relativePath,
  isExpanded,
  onToggleExpand,
  onClose,
}: FilePreviewPaneProps) {
  const isMarkdown = isMarkdownFile(relativePath);
  const [data, setData] = useState<FilePreviewData | null>(null);
  const [activeTab, setActiveTab] = useState<PreviewTab>(
    isMarkdown ? "preview" : "raw"
  );
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadFile = useCallback(
    async (preserveTab = false) => {
      setIsLoading(true);
      setError(null);
      try {
        const res = await invoke<FilePreviewData>("read_file_content", {
          repoPath,
          relativePath,
        });
        setData(res);
        if (!preserveTab) {
          if (isMarkdownFile(relativePath)) {
            setActiveTab("preview");
          } else if (res.diff.trim()) {
            setActiveTab("diff");
          } else {
            setActiveTab("raw");
          }
        }
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      } finally {
        setIsLoading(false);
      }
    },
    [repoPath, relativePath]
  );

  useEffect(() => {
    loadFile(false);
  }, [loadFile]);

  const hasDiff = Boolean(data?.diff.trim());

  return (
    <div className="flex h-full min-h-[280px] flex-col overflow-hidden rounded-lg border border-[#27272a] bg-[#09090b]">
      {/* Header */}
      <div className="flex h-9 shrink-0 items-center justify-between border-b border-[#27272a] bg-zinc-950/90 px-3 select-none">
        <div className="flex min-w-0 items-center gap-2">
          <FileCode2 className="h-3.5 w-3.5 shrink-0 text-indigo-400" />
          <span
            className="truncate font-mono text-xs text-zinc-200"
            title={relativePath}
          >
            {relativePath}
          </span>
          {data?.truncated && (
            <span className="shrink-0 rounded bg-amber-500/15 px-1.5 py-0.5 text-[10px] text-amber-300">
              512 KB limit
            </span>
          )}
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          <div className="flex items-center rounded-md border border-[#27272a] bg-[#09090b] p-0.5">
            {isMarkdown && (
              <button
                type="button"
                onClick={() => setActiveTab("preview")}
                className={`inline-flex items-center gap-1 rounded px-2 py-0.5 text-[10px] font-medium transition-colors ${
                  activeTab === "preview"
                    ? "bg-zinc-800 text-zinc-100"
                    : "text-zinc-500 hover:text-zinc-300"
                }`}
              >
                <Eye className="h-3 w-3" />
                Preview
              </button>
            )}
            <button
              type="button"
              onClick={() => setActiveTab("raw")}
              className={`inline-flex items-center gap-1 rounded px-2 py-0.5 text-[10px] font-medium transition-colors ${
                activeTab === "raw"
                  ? "bg-zinc-800 text-zinc-100"
                  : "text-zinc-500 hover:text-zinc-300"
              }`}
            >
              <Code2 className="h-3 w-3" />
              Raw
            </button>
            <button
              type="button"
              onClick={() => setActiveTab("diff")}
              disabled={!hasDiff}
              className={`inline-flex items-center gap-1 rounded px-2 py-0.5 text-[10px] font-medium transition-colors disabled:cursor-not-allowed disabled:opacity-40 ${
                activeTab === "diff"
                  ? "bg-zinc-800 text-zinc-100"
                  : "text-zinc-500 hover:text-zinc-300"
              }`}
            >
              <GitCompare className="h-3 w-3" />
              Diff
              {hasDiff && (
                <span className="h-1.5 w-1.5 rounded-full bg-amber-400" />
              )}
            </button>
          </div>

          <button
            type="button"
            onClick={() => loadFile(true)}
            title="Reload file"
            className="rounded p-1 text-zinc-500 transition-colors hover:bg-zinc-800 hover:text-zinc-200"
          >
            <RefreshCw
              className={`h-3.5 w-3.5 ${isLoading ? "animate-spin" : ""}`}
            />
          </button>

          <button
            type="button"
            onClick={onToggleExpand}
            title={isExpanded ? "Split with agents" : "Expand file viewer"}
            className="rounded p-1 text-zinc-500 transition-colors hover:bg-zinc-800 hover:text-zinc-200"
          >
            {isExpanded ? (
              <Minimize2 className="h-3.5 w-3.5" />
            ) : (
              <Maximize2 className="h-3.5 w-3.5" />
            )}
          </button>

          <button
            type="button"
            onClick={onClose}
            title="Close file viewer"
            className="rounded p-1 text-zinc-500 transition-colors hover:bg-rose-500/15 hover:text-rose-400"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Body */}
      <div className="min-h-0 flex-1 overflow-auto bg-[#09090b] p-4">
        {isLoading && !data ? (
          <div className="flex h-full items-center justify-center text-xs text-zinc-500">
            Loading file...
          </div>
        ) : error ? (
          <div className="rounded border border-rose-500/30 bg-rose-500/10 p-3 text-xs text-rose-300">
            {error}
          </div>
        ) : data?.isBinary && activeTab !== "diff" ? (
          <div className="flex h-full items-center justify-center text-xs text-zinc-500">
            Binary file preview is not supported.
          </div>
        ) : activeTab === "diff" ? (
          hasDiff ? (
            <div className="space-y-0.5 font-mono text-xs leading-5">
              {data!.diff.split("\n").map((line, i) => {
                let lineClass = "text-zinc-400";
                if (line.startsWith("+") && !line.startsWith("+++")) {
                  lineClass = "bg-emerald-500/10 text-emerald-300";
                } else if (line.startsWith("-") && !line.startsWith("---")) {
                  lineClass = "bg-rose-500/10 text-rose-300";
                } else if (line.startsWith("@@")) {
                  lineClass = "bg-indigo-500/10 text-indigo-300";
                } else if (
                  line.startsWith("diff ") ||
                  line.startsWith("index ") ||
                  line.startsWith("---") ||
                  line.startsWith("+++")
                ) {
                  lineClass = "text-zinc-500";
                }

                return (
                  <div
                    key={i}
                    className={`whitespace-pre-wrap break-all px-2 ${lineClass}`}
                  >
                    {line || " "}
                  </div>
                );
              })}
            </div>
          ) : (
            <div className="flex h-full items-center justify-center text-xs text-zinc-500">
              No uncommitted diff for this file.
            </div>
          )
        ) : activeTab === "preview" && isMarkdown ? (
          <div className="mx-auto max-w-3xl">
            <MarkdownRenderer content={data?.content ?? ""} />
          </div>
        ) : (
          <CodeHighlighter
            code={data?.content ?? ""}
            language={relativePath}
            showLineNumbers
          />
        )}
      </div>
    </div>
  );
}
