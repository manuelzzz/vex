import { useEffect } from "react";

export interface ShortcutHandlers {
  onNewAgent: () => void;
  onCloseFocusedAgent: () => void;
  onToggleSidebar: () => void;
  onOpenCommandPalette: () => void;
  onToggleShortcutsHelp: () => void;
  onToggleMaximizeFocused: () => void;
  onFocusAgentByIndex: (index: number) => void;
}

export const GLOBAL_SHORTCUT_KEYS = new Set([
  "n",
  "w",
  "b",
  "k",
  "/",
  "1",
  "2",
  "3",
  "4",
  "5",
  "6",
  "7",
  "8",
  "9",
]);

/**
 * Returns true if the keyboard event is a Vex global shortcut that xterm.js
 * should let bubble up to the window handler instead of consuming.
 */
export function isGlobalShortcutEvent(e: KeyboardEvent): boolean {
  if (!(e.metaKey || e.ctrlKey) || e.altKey) {
    return false;
  }
  const key = e.key.toLowerCase();
  if (e.shiftKey) {
    return key === "m";
  }
  return GLOBAL_SHORTCUT_KEYS.has(key);
}

function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  // xterm.js uses an internal textarea with class "xterm-helper-textarea";
  // global Cmd/Ctrl shortcuts must still work when inside xterm.
  if (target.classList.contains("xterm-helper-textarea")) {
    return false;
  }
  const tag = target.tagName;
  return (
    tag === "INPUT" ||
    tag === "TEXTAREA" ||
    tag === "SELECT" ||
    target.isContentEditable
  );
}

/**
 * Registers global keyboard shortcuts for Vex (Cmd/Ctrl + N/W/B/K///1..4 and ?).
 */
export function useKeyboardShortcuts(handlers: ShortcutHandlers) {
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      // `?` outside of inputs/terminals opens the shortcuts cheat sheet
      if (
        e.key === "?" &&
        !e.metaKey &&
        !e.ctrlKey &&
        !e.altKey &&
        !isEditableTarget(e.target) &&
        !(
          e.target instanceof HTMLElement &&
          e.target.classList.contains("xterm-helper-textarea")
        )
      ) {
        e.preventDefault();
        handlers.onToggleShortcutsHelp();
        return;
      }

      if (!isGlobalShortcutEvent(e)) return;

      const key = e.key.toLowerCase();
      e.preventDefault();
      e.stopPropagation();

      if (e.shiftKey && key === "m") {
        handlers.onToggleMaximizeFocused();
        return;
      }

      switch (key) {
        case "n":
          handlers.onNewAgent();
          break;
        case "w":
          handlers.onCloseFocusedAgent();
          break;
        case "b":
          handlers.onToggleSidebar();
          break;
        case "k":
          handlers.onOpenCommandPalette();
          break;
        case "/":
          handlers.onToggleShortcutsHelp();
          break;
        case "1":
        case "2":
        case "3":
        case "4":
        case "5":
        case "6":
        case "7":
        case "8":
        case "9":
          handlers.onFocusAgentByIndex(Number(key) - 1);
          break;
      }
    };

    window.addEventListener("keydown", handleKeyDown, true);
    return () => window.removeEventListener("keydown", handleKeyDown, true);
  }, [handlers]);
}
