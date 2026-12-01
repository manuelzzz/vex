import {
  Command,
  Columns2,
  Cpu,
  HelpCircle,
  LayoutGrid,
  PanelLeft,
  Plus,
  Square,
  Users,
} from "lucide-react";
import { GridLayout, useVexStore } from "../store/useVexStore";

interface HeaderProps {
  onOpenSpawnAgent: () => void;
  onOpenTeamTemplates: () => void;
  onOpenCommandPalette: () => void;
  onOpenShortcuts: () => void;
}

const LAYOUT_OPTIONS: {
  id: GridLayout;
  label: string;
  title: string;
  Icon: typeof Square;
}[] = [
  { id: "focus", label: "1×1", title: "Focus (1 column)", Icon: Square },
  { id: "split", label: "2×1", title: "Split (2 columns)", Icon: Columns2 },
  { id: "grid", label: "2×2", title: "Grid (2×2)", Icon: LayoutGrid },
];

export function Header({
  onOpenSpawnAgent,
  onOpenTeamTemplates,
  onOpenCommandPalette,
  onOpenShortcuts,
}: HeaderProps) {
  const agents = useVexStore((s) => s.agents);
  const repos = useVexStore((s) => s.repos);
  const gridLayout = useVexStore((s) => s.gridLayout);
  const isSidebarOpen = useVexStore((s) => s.isSidebarOpen);
  const setGridLayout = useVexStore((s) => s.setGridLayout);
  const toggleSidebar = useVexStore((s) => s.toggleSidebar);

  const runningCount = agents.filter(
    (a) => a.status !== "exited" && a.status !== "error"
  ).length;
  const waitingCount = agents.filter(
    (a) => a.status === "waiting_input"
  ).length;

  return (
    <header
      data-tauri-drag-region
      className="flex h-12 shrink-0 items-center justify-between border-b border-[#27272a] bg-[#09090b] pr-4 pl-20 select-none"
    >
      {/* Brand */}
      <div data-tauri-drag-region className="flex items-center gap-3">
        <div className="flex h-7 w-7 items-center justify-center rounded-md border border-indigo-500/40 bg-indigo-500/15 text-indigo-400">
          <Cpu className="h-4 w-4" />
        </div>
        <div data-tauri-drag-region className="flex items-baseline gap-2.5">
          <h1 className="text-sm font-bold tracking-widest text-zinc-100">
            VEX
          </h1>
          <span className="hidden text-xs text-zinc-500 sm:inline">
            Your agents orchestrator
          </span>
        </div>
      </div>

      {/* Layout Controls + Global Status + Primary Action */}
      <div className="flex items-center gap-2.5">
        <button
          type="button"
          onClick={toggleSidebar}
          title="Toggle Sidebar (⌘B)"
          className={`rounded-md border p-1.5 transition-colors ${
            isSidebarOpen
              ? "border-[#27272a] bg-zinc-900 text-zinc-200 hover:bg-zinc-800"
              : "border-[#27272a] bg-zinc-950 text-zinc-500 hover:text-zinc-200"
          }`}
        >
          <PanelLeft className="h-3.5 w-3.5" />
        </button>

        <div
          className="hidden items-center rounded-md border border-[#27272a] bg-zinc-950 p-0.5 sm:flex"
          role="group"
          aria-label="Grid layout"
        >
          {LAYOUT_OPTIONS.map(({ id, label, title, Icon }) => {
            const active = gridLayout === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => setGridLayout(id)}
                title={title}
                className={`inline-flex items-center gap-1 rounded px-2 py-1 text-[11px] font-medium transition-colors ${
                  active
                    ? "bg-zinc-800 text-zinc-100"
                    : "text-zinc-500 hover:text-zinc-300"
                }`}
              >
                <Icon className="h-3 w-3" />
                <span>{label}</span>
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-2 rounded-full border border-[#27272a] bg-zinc-950 px-3 py-1 text-xs">
          <span
            className={`h-2 w-2 rounded-full ${
              waitingCount > 0
                ? "bg-amber-400 animate-pulse shadow-[0_0_8px_rgba(251,191,36,0.7)]"
                : runningCount > 0
                  ? "bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.6)]"
                  : "bg-zinc-600"
            }`}
          />
          <span className="font-mono text-[11px] text-zinc-300">
            {runningCount}{" "}
            {runningCount === 1 ? "agent active" : "agents active"}
          </span>
          {waitingCount > 0 && (
            <span className="rounded-full bg-amber-500/15 px-1.5 py-0.5 font-mono text-[10px] text-amber-300">
              {waitingCount} waiting
            </span>
          )}
        </div>

        <button
          type="button"
          onClick={onOpenCommandPalette}
          title="Command Palette & Snippets (⌘K)"
          className="hidden items-center gap-1.5 rounded-md border border-[#27272a] bg-zinc-950 px-2.5 py-1 text-[11px] text-zinc-400 transition-colors hover:border-zinc-700 hover:text-zinc-200 md:inline-flex"
        >
          <Command className="h-3 w-3 text-indigo-400" />
          <span>Snippets</span>
          <kbd className="rounded bg-zinc-900 px-1 font-mono text-[10px] text-zinc-500">
            ⌘K
          </kbd>
        </button>

        <button
          type="button"
          onClick={onOpenShortcuts}
          title="Keyboard Shortcuts (⌘/)"
          className="rounded-md border border-[#27272a] bg-zinc-950 p-1.5 text-zinc-400 transition-colors hover:border-zinc-700 hover:text-zinc-200"
        >
          <HelpCircle className="h-3.5 w-3.5" />
        </button>

        <button
          type="button"
          onClick={onOpenTeamTemplates}
          disabled={repos.length === 0}
          title="Launch Team Template"
          className="hidden items-center gap-1 rounded-md border border-[#27272a] bg-zinc-950 px-2.5 py-1.5 text-[11px] font-medium text-zinc-300 transition-colors hover:border-zinc-700 hover:text-zinc-100 disabled:cursor-not-allowed disabled:opacity-40 sm:inline-flex"
        >
          <Users className="h-3.5 w-3.5 text-indigo-400" />
          <span>Teams</span>
        </button>

        <button
          type="button"
          onClick={onOpenSpawnAgent}
          disabled={repos.length === 0}
          title={
            repos.length === 0
              ? "Add a repository first"
              : "Spawn a new agent terminal (⌘N)"
          }
          className="inline-flex items-center gap-1.5 rounded-md bg-indigo-600 px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-indigo-500 disabled:cursor-not-allowed disabled:opacity-40"
        >
          <Plus className="h-3.5 w-3.5" />
          Spawn Agent
        </button>
      </div>
    </header>
  );
}
