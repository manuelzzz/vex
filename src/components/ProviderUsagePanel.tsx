import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  BarChart3,
  ChevronDown,
  ChevronUp,
  Clock,
  RefreshCw,
  RotateCcw,
  SlidersHorizontal,
} from "lucide-react";
import { ProviderId, useVexStore } from "../store/useVexStore";

interface RealProviderWindow {
  provider: string;
  tokensUsed: number;
  cacheReadTokens: number;
  requestsCount: number;
  windowStartMs?: number | null;
  resetsAtMs?: number | null;
  source: string;
}

interface ProviderMeta {
  id: ProviderId;
  label: string;
  barClass: string;
  dotClass: string;
  usesTokens?: boolean;
}

const PROVIDERS: ProviderMeta[] = [
  {
    id: "claude",
    label: "Claude Code",
    barClass: "bg-amber-400",
    dotClass: "bg-amber-400",
    usesTokens: true,
  },
  {
    id: "gemini",
    label: "Gemini CLI",
    barClass: "bg-sky-400",
    dotClass: "bg-sky-400",
  },
  {
    id: "agy",
    label: "Antigravity",
    barClass: "bg-indigo-400",
    dotClass: "bg-indigo-400",
  },
  {
    id: "aider",
    label: "Aider",
    barClass: "bg-emerald-400",
    dotClass: "bg-emerald-400",
  },
  {
    id: "custom",
    label: "Custom",
    barClass: "bg-zinc-400",
    dotClass: "bg-zinc-400",
  },
];

type UsageMode = "real" | "share";

function formatDuration(seconds: number): string {
  if (seconds < 60) return `${seconds}s`;
  const mins = Math.floor(seconds / 60);
  if (mins < 60) return `${mins}m`;
  const hrs = Math.floor(mins / 60);
  return `${hrs}h ${mins % 60}m`;
}

function formatCountdown(msRemaining: number): string {
  if (msRemaining <= 0) return "resetting...";
  const totalSecs = Math.floor(msRemaining / 1000);
  const h = Math.floor(totalSecs / 3600);
  const m = Math.floor((totalSecs % 3600) / 60);
  const s = totalSecs % 60;
  if (h > 0) return `${h}h ${m}m`;
  if (m > 0) return `${m}m ${s}s`;
  return `${s}s`;
}

function formatTokens(tokens: number): string {
  if (tokens >= 1_000_000) return `${(tokens / 1_000_000).toFixed(1)}M`;
  if (tokens >= 1_000) return `${(tokens / 1_000).toFixed(1)}k`;
  return String(tokens);
}

export function ProviderUsagePanel() {
  const providerUsage = useVexStore((s) => s.providerUsage);
  const setProviderQuotaLimit = useVexStore((s) => s.setProviderQuotaLimit);
  const setProviderTokenBudget = useVexStore((s) => s.setProviderTokenBudget);
  const resetProviderUsage = useVexStore((s) => s.resetProviderUsage);

  const [isCollapsed, setIsCollapsed] = useState(false);
  const [mode, setMode] = useState<UsageMode>("real");
  const [isEditingBudgets, setIsEditingBudgets] = useState(false);
  const [realWindows, setRealWindows] = useState<
    Record<string, RealProviderWindow>
  >({});
  const [isRefreshing, setIsRefreshing] = useState(false);
  const [nowMs, setNowMs] = useState(() => Date.now());

  const fetchRealUsage = useCallback(async (silent = false) => {
    if (!silent) setIsRefreshing(true);
    try {
      const list = await invoke<RealProviderWindow[]>("get_provider_real_usage");
      const map: Record<string, RealProviderWindow> = {};
      for (const item of list) {
        map[item.provider] = item;
      }
      setRealWindows(map);
    } catch {
      // Keep previous reading if local scan fails
    } finally {
      if (!silent) setIsRefreshing(false);
    }
  }, []);

  useEffect(() => {
    fetchRealUsage(false);
    const poll = window.setInterval(() => fetchRealUsage(true), 15_000);
    return () => window.clearInterval(poll);
  }, [fetchRealUsage]);

  useEffect(() => {
    if (isCollapsed || mode !== "real") return;
    const tick = window.setInterval(() => setNowMs(Date.now()), 1000);
    return () => window.clearInterval(tick);
  }, [isCollapsed, mode]);

  const totalSessions = PROVIDERS.reduce(
    (sum, p) => sum + (providerUsage[p.id]?.sessions ?? 0),
    0
  );
  const totalSeconds = PROVIDERS.reduce(
    (sum, p) => sum + (providerUsage[p.id]?.activeSeconds ?? 0),
    0
  );

  const useTimeWeight = totalSeconds > 0;
  const totalWeight = useTimeWeight ? totalSeconds : totalSessions;

  return (
    <div className="border-t border-[#27272a] bg-zinc-950/60">
      {/* Header */}
      <div className="flex items-center justify-between px-3 py-2">
        <button
          type="button"
          onClick={() => setIsCollapsed((v) => !v)}
          className="flex items-center gap-1.5 text-[11px] font-semibold tracking-wider text-zinc-400 uppercase hover:text-zinc-200"
        >
          <BarChart3 className="h-3.5 w-3.5 text-indigo-400" />
          <span>AI Quota</span>
          {isCollapsed ? (
            <ChevronUp className="h-3 w-3 text-zinc-500" />
          ) : (
            <ChevronDown className="h-3 w-3 text-zinc-500" />
          )}
        </button>

        {!isCollapsed && (
          <div className="flex items-center gap-1">
            <div className="flex items-center rounded border border-[#27272a] bg-[#09090b] p-0.5 text-[10px]">
              <button
                type="button"
                onClick={() => setMode("real")}
                className={`rounded px-1.5 py-0.5 font-medium transition-colors ${
                  mode === "real"
                    ? "bg-zinc-800 text-zinc-100"
                    : "text-zinc-500 hover:text-zinc-300"
                }`}
              >
                5h Real
              </button>
              <button
                type="button"
                onClick={() => setMode("share")}
                className={`rounded px-1.5 py-0.5 font-medium transition-colors ${
                  mode === "share"
                    ? "bg-zinc-800 text-zinc-100"
                    : "text-zinc-500 hover:text-zinc-300"
                }`}
              >
                Share
              </button>
            </div>

            {mode === "real" ? (
              <>
                <button
                  type="button"
                  onClick={() => fetchRealUsage(false)}
                  title="Refresh local CLI usage logs"
                  className="rounded p-1 text-zinc-500 transition-colors hover:bg-zinc-800 hover:text-zinc-200"
                >
                  <RefreshCw
                    className={`h-3 w-3 ${isRefreshing ? "animate-spin" : ""}`}
                  />
                </button>
                <button
                  type="button"
                  onClick={() => setIsEditingBudgets((v) => !v)}
                  title="Configure 5h window budgets"
                  className={`rounded p-1 transition-colors ${
                    isEditingBudgets
                      ? "bg-indigo-500/20 text-indigo-300"
                      : "text-zinc-500 hover:bg-zinc-800 hover:text-zinc-200"
                  }`}
                >
                  <SlidersHorizontal className="h-3 w-3" />
                </button>
              </>
            ) : (
              <button
                type="button"
                onClick={resetProviderUsage}
                title="Reset session counters"
                className="rounded p-1 text-zinc-500 transition-colors hover:bg-zinc-800 hover:text-rose-400"
              >
                <RotateCcw className="h-3 w-3" />
              </button>
            )}
          </div>
        )}
      </div>

      {!isCollapsed && (
        <div className="space-y-2 px-3 pb-2.5">
          {/* Stacked Share Bar */}
          {mode === "share" && (
            <div className="flex h-1.5 w-full overflow-hidden rounded-full bg-zinc-900">
              {totalWeight === 0 ? (
                <div className="h-full w-full bg-zinc-800/60" />
              ) : (
                PROVIDERS.map((p) => {
                  const stats = providerUsage[p.id];
                  const weight = useTimeWeight
                    ? stats?.activeSeconds ?? 0
                    : stats?.sessions ?? 0;
                  const pct = (weight / totalWeight) * 100;
                  if (pct <= 0) return null;
                  return (
                    <div
                      key={p.id}
                      style={{ width: `${pct}%` }}
                      className={`h-full transition-all duration-300 ${p.barClass}`}
                      title={`${p.label}: ${Math.round(pct)}%`}
                    />
                  );
                })
              )}
            </div>
          )}

          {/* Per-provider rows */}
          <div className="space-y-2">
            {PROVIDERS.map((p) => {
              const stats = providerUsage[p.id] ?? {
                sessions: 0,
                activeSeconds: 0,
                quotaLimit: 50,
                tokenBudget5h: 500_000,
              };
              const real = realWindows[p.id];

              if (mode === "share") {
                const weight = useTimeWeight
                  ? stats.activeSeconds
                  : stats.sessions;
                const sharePct =
                  totalWeight > 0
                    ? Math.round((weight / totalWeight) * 100)
                    : 0;

                return (
                  <div
                    key={p.id}
                    className="flex items-center justify-between text-[11px]"
                  >
                    <div className="flex items-center gap-1.5 text-zinc-300">
                      <span
                        className={`h-1.5 w-1.5 rounded-full ${p.dotClass}`}
                      />
                      <span>{p.label}</span>
                    </div>
                    <div className="flex items-center gap-1.5 font-mono text-[10px]">
                      <span className="text-zinc-500">
                        {stats.activeSeconds > 0
                          ? formatDuration(stats.activeSeconds)
                          : `${stats.sessions}x`}
                      </span>
                      <span className="w-8 text-right font-semibold text-zinc-200">
                        {sharePct}%
                      </span>
                    </div>
                  </div>
                );
              }

              // Real 5h Window mode
              const ptyLimitActive =
                stats.hitLimitUntilMs !== undefined &&
                stats.hitLimitUntilMs > nowMs;

              const effectiveResetMs = ptyLimitActive
                ? stats.hitLimitUntilMs
                : real?.resetsAtMs && real.resetsAtMs > nowMs
                  ? real.resetsAtMs
                  : null;

              let pct = 0;
              let detailText = "0%";

              if (ptyLimitActive) {
                pct = 100;
                detailText = "limit hit";
              } else if (p.usesTokens && real && real.source === "local_logs") {
                const budget = stats.tokenBudget5h ?? 500_000;
                pct = Math.min(100, Math.round((real.tokensUsed / budget) * 100));
                detailText = `${formatTokens(real.tokensUsed)} tok · ${real.requestsCount}r`;
              } else if (real && real.source === "local_logs") {
                const limit = Math.max(1, stats.quotaLimit);
                pct = Math.min(
                  100,
                  Math.round((real.requestsCount / limit) * 100)
                );
                detailText = `${real.requestsCount}/${limit} req`;
              } else {
                const limit = Math.max(1, stats.quotaLimit);
                pct = Math.min(100, Math.round((stats.sessions / limit) * 100));
                detailText = `${stats.sessions}/${limit} ses`;
              }

              return (
                <div key={p.id} className="space-y-1">
                  <div className="flex items-center justify-between text-[11px]">
                    <div className="flex items-center gap-1.5 text-zinc-300">
                      <span
                        className={`h-1.5 w-1.5 rounded-full ${p.dotClass}`}
                      />
                      <span>{p.label}</span>
                    </div>

                    <div className="flex items-center gap-1.5 font-mono text-[10px]">
                      {isEditingBudgets ? (
                        p.usesTokens ? (
                          <label className="flex items-center gap-0.5 text-zinc-500">
                            <input
                              type="number"
                              min={10}
                              max={10000}
                              value={Math.round(
                                (stats.tokenBudget5h ?? 500_000) / 1000
                              )}
                              onChange={(e) =>
                                setProviderTokenBudget(
                                  p.id,
                                  Number(e.target.value) * 1000
                                )
                              }
                              className="w-12 rounded border border-[#27272a] bg-[#09090b] px-1 py-0 text-right text-[10px] text-zinc-200 focus:border-indigo-500 focus:outline-none"
                              title="5h token budget (in thousands)"
                            />
                            <span>k</span>
                          </label>
                        ) : (
                          <input
                            type="number"
                            min={1}
                            max={9999}
                            value={stats.quotaLimit}
                            onChange={(e) =>
                              setProviderQuotaLimit(p.id, Number(e.target.value))
                            }
                            className="w-12 rounded border border-[#27272a] bg-[#09090b] px-1 py-0 text-right text-[10px] text-zinc-200 focus:border-indigo-500 focus:outline-none"
                            title="5h request/session limit"
                          />
                        )
                      ) : (
                        <span className="text-zinc-500">{detailText}</span>
                      )}
                      <span
                        className={`w-8 text-right font-semibold ${
                          pct >= 90
                            ? "text-rose-400"
                            : pct >= 70
                              ? "text-amber-300"
                              : "text-zinc-200"
                        }`}
                      >
                        {pct}%
                      </span>
                    </div>
                  </div>

                  <div className="h-1 w-full overflow-hidden rounded-full bg-zinc-900">
                    <div
                      style={{ width: `${pct}%` }}
                      className={`h-full transition-all duration-300 ${
                        pct >= 90
                          ? "bg-rose-500"
                          : pct >= 70
                            ? "bg-amber-400"
                            : p.barClass
                      }`}
                    />
                  </div>

                  {effectiveResetMs && (
                    <div className="flex items-center gap-1 font-mono text-[10px] text-zinc-500">
                      <Clock className="h-2.5 w-2.5 text-zinc-600" />
                      <span>
                        Resets in {formatCountdown(effectiveResetMs - nowMs)}
                      </span>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}
