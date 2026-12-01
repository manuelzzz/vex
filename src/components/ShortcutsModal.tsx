import { useEffect } from "react";
import { Keyboard, X } from "lucide-react";

interface ShortcutsModalProps {
  isOpen: boolean;
  onClose: () => void;
}

const SHORTCUTS = [
  { keys: ["⌘", "N"], description: "Spawn new agent in active repository" },
  { keys: ["⌘", "W"], description: "Close / kill currently focused agent" },
  { keys: ["⌘", "1–9"], description: "Focus terminal of Agent #1 through #9" },
  { keys: ["⌘", "⇧", "M"], description: "Maximize / restore focused agent pane" },
  { keys: ["⌘", "B"], description: "Toggle left sidebar visibility" },
  { keys: ["⌘", "K"], description: "Open Global Command Bar & Snippets" },
  { keys: ["⌘", "/"], description: "Toggle this keyboard shortcuts reference" },
  { keys: ["?"], description: "Open shortcuts reference (outside terminal)" },
];

export function ShortcutsModal({ isOpen, onClose }: ShortcutsModalProps) {
  useEffect(() => {
    if (!isOpen) return;
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [isOpen, onClose]);

  if (!isOpen) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-xs"
      onClick={onClose}
    >
      <div
        className="w-full max-w-md rounded-lg border border-[#27272a] bg-zinc-950 p-5 shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-4 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Keyboard className="h-4 w-4 text-indigo-400" />
            <h2 className="text-sm font-semibold text-zinc-100">
              Keyboard Shortcuts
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

        <div className="space-y-2">
          {SHORTCUTS.map((item) => (
            <div
              key={item.description}
              className="flex items-center justify-between rounded-md border border-[#27272a]/70 bg-[#09090b] px-3 py-2"
            >
              <span className="text-xs text-zinc-300">{item.description}</span>
              <div className="flex items-center gap-1">
                {item.keys.map((k) => (
                  <kbd
                    key={k}
                    className="rounded border border-[#27272a] bg-zinc-900 px-1.5 py-0.5 font-mono text-[11px] text-zinc-200"
                  >
                    {k}
                  </kbd>
                ))}
              </div>
            </div>
          ))}
        </div>

        <p className="mt-3 text-[11px] text-zinc-500">
          On Windows/Linux, use <kbd className="font-mono text-zinc-400">Ctrl</kbd> instead of{" "}
          <kbd className="font-mono text-zinc-400">⌘</kbd>.
        </p>
      </div>
    </div>
  );
}
