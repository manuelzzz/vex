import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";
import { ToastItem, useVexStore } from "../store/useVexStore";

const TOAST_STYLES: Record<
  ToastItem["type"],
  { border: string; iconClass: string; Icon: typeof Info }
> = {
  info: {
    border: "border-indigo-500/40",
    iconClass: "text-indigo-400",
    Icon: Info,
  },
  success: {
    border: "border-emerald-500/40",
    iconClass: "text-emerald-400",
    Icon: CheckCircle2,
  },
  error: {
    border: "border-rose-500/40",
    iconClass: "text-rose-400",
    Icon: AlertCircle,
  },
};

export function ToastContainer() {
  const toasts = useVexStore((s) => s.toasts);
  const dismissToast = useVexStore((s) => s.dismissToast);

  if (toasts.length === 0) return null;

  return (
    <div className="pointer-events-none fixed right-4 bottom-4 z-50 flex w-80 flex-col gap-2">
      {toasts.map((toast) => {
        const style = TOAST_STYLES[toast.type];
        const Icon = style.Icon;
        return (
          <div
            key={toast.id}
            className={`pointer-events-auto flex items-start gap-2.5 rounded-lg border bg-zinc-950/95 px-3 py-2.5 shadow-xl backdrop-blur-xs ${style.border}`}
          >
            <Icon className={`mt-0.5 h-4 w-4 shrink-0 ${style.iconClass}`} />
            <p className="min-w-0 flex-1 text-xs leading-relaxed text-zinc-200">
              {toast.message}
            </p>
            <button
              type="button"
              onClick={() => dismissToast(toast.id)}
              className="rounded p-0.5 text-zinc-500 hover:bg-zinc-900 hover:text-zinc-200"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        );
      })}
    </div>
  );
}
