import { useEffect, useRef, useState } from "react";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { FitAddon } from "@xterm/addon-fit";
import { SearchAddon } from "@xterm/addon-search";
import { Terminal } from "@xterm/xterm";
import { ChevronDown, ChevronUp, Search, X } from "lucide-react";
import { isGlobalShortcutEvent } from "../hooks/useKeyboardShortcuts";
import { ipc, PtyQuotaPayload, PtyRuntimeStatus } from "../lib/ipc";
import { inferProviderFromCmd, useVexStore } from "../store/useVexStore";

interface TerminalPaneProps {
  sessionId: string;
  cwd: string;
  shellCmd?: string;
  initialPrompt?: string;
  isFocused: boolean;
  onFocus: () => void;
}

const terminalBufferReaders = new Map<string, () => string>();

/**
 * Reads the clean, ANSI-free scrollback text of an active terminal session.
 */
export function readTerminalBuffer(sessionId: string): string {
  return terminalBufferReaders.get(sessionId)?.() ?? "";
}

export function TerminalPane({
  sessionId,
  cwd,
  shellCmd,
  initialPrompt,
  isFocused,
  onFocus,
}: TerminalPaneProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const terminalRef = useRef<Terminal | null>(null);
  const fitAddonRef = useRef<FitAddon | null>(null);
  const searchAddonRef = useRef<SearchAddon | null>(null);
  const setAgentStatus = useVexStore((s) => s.setAgentStatus);
  const terminalFontSize = useVexStore((s) => s.terminalFontSize);
  const adjustTerminalFontSize = useVexStore((s) => s.adjustTerminalFontSize);
  const resetTerminalFontSize = useVexStore((s) => s.resetTerminalFontSize);

  const [isSearchOpen, setIsSearchOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    const term = new Terminal({
      cursorBlink: true,
      cursorStyle: "bar",
      fontSize: useVexStore.getState().terminalFontSize,
      lineHeight: 1.35,
      fontFamily:
        '"JetBrains Mono", "SF Mono", "Fira Code", Menlo, Monaco, Consolas, monospace',
      theme: {
        background: "#09090b",
        foreground: "#e4e4e7",
        cursor: "#818cf8",
        cursorAccent: "#09090b",
        selectionBackground: "rgba(99, 102, 241, 0.3)",
        black: "#18181b",
        red: "#f87171",
        green: "#4ade80",
        yellow: "#facc15",
        blue: "#60a5fa",
        magenta: "#c084fc",
        cyan: "#22d3ee",
        white: "#e4e4e7",
        brightBlack: "#52525b",
        brightRed: "#fca5a5",
        brightGreen: "#86efac",
        brightYellow: "#fde047",
        brightBlue: "#93c5fd",
        brightMagenta: "#d8b4fe",
        brightCyan: "#67e8f9",
        brightWhite: "#fafafa",
      },
      scrollback: 5000,
      allowProposedApi: true,
    });

    const fitAddon = new FitAddon();
    const searchAddon = new SearchAddon();
    term.loadAddon(fitAddon);
    term.loadAddon(searchAddon);
    term.open(container);

    // Let global Vex shortcuts (Cmd/Ctrl + N/W/B/K///1..9/Shift+M) bypass xterm.js,
    // and handle terminal-local Cmd+F / Cmd++/Cmd+-/Cmd+0.
    term.attachCustomKeyEventHandler((e) => {
      if (isGlobalShortcutEvent(e)) {
        return false;
      }
      if (e.type === "keydown" && (e.metaKey || e.ctrlKey) && !e.altKey) {
        const key = e.key.toLowerCase();
        if (key === "f" && !e.shiftKey) {
          e.preventDefault();
          setIsSearchOpen(true);
          return false;
        }
        if (key === "=" || key === "+") {
          e.preventDefault();
          adjustTerminalFontSize(1);
          return false;
        }
        if (key === "-") {
          e.preventDefault();
          adjustTerminalFontSize(-1);
          return false;
        }
        if (key === "0") {
          e.preventDefault();
          resetTerminalFontSize();
          return false;
        }
      }
      return true;
    });

    terminalRef.current = term;
    fitAddonRef.current = fitAddon;
    searchAddonRef.current = searchAddon;

    terminalBufferReaders.set(sessionId, () => {
      const buf = term.buffer.active;
      const lines: string[] = [];
      for (let i = 0; i < buf.length; i++) {
        const line = buf.getLine(i);
        if (line) lines.push(line.translateToString(true));
      }
      while (lines.length > 0 && lines[lines.length - 1] === "") {
        lines.pop();
      }
      return lines.join("\n");
    });

    let disposed = false;
    let unlistenOutput: UnlistenFn | null = null;
    let unlistenStatus: UnlistenFn | null = null;
    let unlistenQuota: UnlistenFn | null = null;
    let unlistenExit: UnlistenFn | null = null;
    let resizeRaf: number | null = null;
    let promptTimer: number | null = null;

    const syncSize = () => {
      if (disposed || !fitAddonRef.current || !terminalRef.current) return;
      try {
        fitAddonRef.current.fit();
        const { rows, cols } = terminalRef.current;
        if (rows > 0 && cols > 0) {
          ipc.resizeSession({ sessionId, rows, cols }).catch(() => {
            // Session may not be ready yet or already exited
          });
        }
      } catch {
        // Ignore fit errors when container is momentarily 0x0
      }
    };

    const dataDisposable = term.onData((data) => {
      const state = useVexStore.getState();
      const current = state.agents.find((a) => a.sessionId === sessionId);
      if (
        current &&
        (current.status === "waiting_input" || current.status === "idle")
      ) {
        setAgentStatus(sessionId, "running");
      }
      ipc.writeToSession({ sessionId, data }).catch(() => {
        // Ignore write failures after process exit
      });
    });

    const resizeObserver = new ResizeObserver(() => {
      if (resizeRaf !== null) {
        cancelAnimationFrame(resizeRaf);
      }
      resizeRaf = requestAnimationFrame(syncSize);
    });
    resizeObserver.observe(container);

    // Register listeners BEFORE spawning PTY so initial shell output is never missed
    const setupPty = async () => {
      try {
        unlistenOutput = await listen<string>(
          `pty-output-${sessionId}`,
          (event) => {
            if (!disposed) {
              term.write(event.payload);
            }
          }
        );

        unlistenStatus = await listen<PtyRuntimeStatus>(
          `pty-status-${sessionId}`,
          (event) => {
            if (disposed) return;
            const nextStatus = event.payload;
            setAgentStatus(sessionId, nextStatus);

            if (nextStatus === "waiting_input") {
              const state = useVexStore.getState();
              const isBackground =
                state.focusedAgentId !== sessionId || document.hidden;
              if (isBackground) {
                const agent = state.agents.find(
                  (a) => a.sessionId === sessionId
                );
                const label = agent ? `${agent.name} (${agent.repoName})` : sessionId;
                ipc.sendNativeNotification({
                  title: "VEX — Agent Waiting for Input",
                  body: `${label} is waiting for your approval or input.`,
                }).catch(() => {});
              }
            }
          }
        );

        unlistenQuota = await listen<PtyQuotaPayload>(
          `pty-quota-${sessionId}`,
          (event) => {
          if (disposed || !event.payload.hitLimit) return;
          const state = useVexStore.getState();
          const agent = state.agents.find((a) => a.sessionId === sessionId);
          const provider =
            agent?.provider && agent.provider !== "shell"
              ? agent.provider
              : inferProviderFromCmd(agent?.shellCmd ?? shellCmd);
          if (provider) {
            state.setProviderQuotaHit(provider, event.payload.resetsAtMs);
          }
        });

        unlistenExit = await listen(`pty-exit-${sessionId}`, () => {
          if (!disposed) {
            setAgentStatus(sessionId, "exited");
            term.writeln("\r\n\x1b[90m[process exited]\x1b[0m");
          }
        });

        if (disposed) return;

        fitAddon.fit();
        await ipc.spawnAgentSession({
          sessionId,
          cwd,
          shellCmd: shellCmd || null,
        });

        if (disposed) return;

        setAgentStatus(sessionId, "running");
        syncSize();
        term.focus();

        const trimmedPrompt = initialPrompt?.trim();
        if (trimmedPrompt) {
          const delayMs = shellCmd?.trim() ? 900 : 250;
          promptTimer = window.setTimeout(() => {
            if (!disposed) {
              ipc.writeToSession({
                sessionId,
                data: `${trimmedPrompt}\r`,
              }).catch(() => {
                // Ignore write failures if session exited early
              });
            }
          }, delayMs);
        }
      } catch (err) {
        if (!disposed) {
          const message = err instanceof Error ? err.message : String(err);
          setAgentStatus(sessionId, "error", message);
          term.writeln(`\r\n\x1b[31m[error] ${message}\x1b[0m`);
        }
      }
    };

    setupPty();

    return () => {
      disposed = true;
      if (resizeRaf !== null) cancelAnimationFrame(resizeRaf);
      if (promptTimer !== null) window.clearTimeout(promptTimer);
      resizeObserver.disconnect();
      dataDisposable.dispose();
      if (unlistenOutput) unlistenOutput();
      if (unlistenStatus) unlistenStatus();
      if (unlistenQuota) unlistenQuota();
      if (unlistenExit) unlistenExit();
      terminalBufferReaders.delete(sessionId);
      term.dispose();
      terminalRef.current = null;
      fitAddonRef.current = null;
      searchAddonRef.current = null;
    };
  }, [
    sessionId,
    cwd,
    shellCmd,
    initialPrompt,
    setAgentStatus,
    adjustTerminalFontSize,
    resetTerminalFontSize,
  ]);

  useEffect(() => {
    const term = terminalRef.current;
    const fit = fitAddonRef.current;
    if (!term || !fit) return;
    if (term.options.fontSize !== terminalFontSize) {
      term.options.fontSize = terminalFontSize;
      fit.fit();
      const { rows, cols } = term;
      if (rows > 0 && cols > 0) {
        ipc.resizeSession({ sessionId, rows, cols }).catch(() => {});
      }
    }
  }, [terminalFontSize, sessionId]);

  useEffect(() => {
    if (isFocused && terminalRef.current && !isSearchOpen) {
      terminalRef.current.focus();
    }
  }, [isFocused, isSearchOpen]);

  return (
    <div className="relative h-full w-full overflow-hidden bg-[#09090b]">
      {isSearchOpen && (
        <div className="absolute top-2 right-3 z-20 flex items-center gap-1 rounded-md border border-[#27272a] bg-zinc-950/95 px-2 py-1 shadow-xl">
          <Search className="h-3 w-3 text-zinc-500" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => {
              const val = e.target.value;
              setSearchQuery(val);
              if (val) {
                searchAddonRef.current?.findNext(val);
              }
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                if (e.shiftKey) {
                  searchAddonRef.current?.findPrevious(searchQuery);
                } else {
                  searchAddonRef.current?.findNext(searchQuery);
                }
              } else if (e.key === "Escape") {
                e.preventDefault();
                setIsSearchOpen(false);
                terminalRef.current?.focus();
              }
            }}
            placeholder="Find in terminal..."
            autoFocus
            className="w-36 bg-transparent text-[11px] text-zinc-100 placeholder:text-zinc-600 focus:outline-none"
          />
          <button
            type="button"
            onClick={() => searchAddonRef.current?.findPrevious(searchQuery)}
            title="Previous match (Shift+Enter)"
            className="rounded p-0.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
          >
            <ChevronUp className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => searchAddonRef.current?.findNext(searchQuery)}
            title="Next match (Enter)"
            className="rounded p-0.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
          >
            <ChevronDown className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => {
              setIsSearchOpen(false);
              terminalRef.current?.focus();
            }}
            title="Close search (Esc)"
            className="rounded p-0.5 text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}
      <div
        ref={containerRef}
        onMouseDown={onFocus}
        className="h-full w-full overflow-hidden bg-[#09090b]"
      />
    </div>
  );
}
