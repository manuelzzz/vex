import { useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import { isGlobalShortcutEvent } from "../hooks/useKeyboardShortcuts";
import { inferProviderFromCmd, useVexStore } from "../store/useVexStore";

interface TerminalPaneProps {
  sessionId: string;
  cwd: string;
  shellCmd?: string;
  initialPrompt?: string;
  isFocused: boolean;
  onFocus: () => void;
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
  const setAgentStatus = useVexStore((s) => s.setAgentStatus);

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    const term = new Terminal({
      cursorBlink: true,
      cursorStyle: "bar",
      fontSize: 12.5,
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
    term.loadAddon(fitAddon);
    term.open(container);

    // Let global Vex shortcuts (Cmd/Ctrl + N/W/B/K///1..4) bypass xterm.js
    term.attachCustomKeyEventHandler((e) => {
      if (isGlobalShortcutEvent(e)) {
        return false;
      }
      return true;
    });

    terminalRef.current = term;
    fitAddonRef.current = fitAddon;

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
          invoke("resize_session", { sessionId, rows, cols }).catch(() => {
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
      invoke("write_to_session", { sessionId, data }).catch(() => {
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

        unlistenStatus = await listen<"running" | "waiting_input" | "idle">(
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
                invoke("send_native_notification", {
                  title: "VEX — Agent Waiting for Input",
                  body: `${label} is waiting for your approval or input.`,
                }).catch(() => {});
              }
            }
          }
        );

        unlistenQuota = await listen<{
          hitLimit: boolean;
          resetsAtMs?: number;
        }>(`pty-quota-${sessionId}`, (event) => {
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
        await invoke("spawn_agent_session", {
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
              invoke("write_to_session", {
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
      term.dispose();
      terminalRef.current = null;
      fitAddonRef.current = null;
    };
  }, [sessionId, cwd, shellCmd, initialPrompt, setAgentStatus]);

  useEffect(() => {
    if (isFocused && terminalRef.current) {
      terminalRef.current.focus();
    }
  }, [isFocused]);

  return (
    <div
      ref={containerRef}
      onMouseDown={onFocus}
      className="h-full w-full overflow-hidden bg-[#09090b]"
    />
  );
}
