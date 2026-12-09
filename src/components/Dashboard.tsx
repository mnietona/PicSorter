import { AlertTriangle, CalendarCheck, CalendarX, Copy, Images } from "lucide-react";
import type { Counters, Progress, Summary } from "../lib/types";
import { phaseKey, type TKey } from "../i18n";
import { baseName, fmtNum, formatBytes, formatDuration } from "../lib/format";

export interface Rates { filesPerSec: number; bytesPerSec: number; etaMs: number }

const TILES: { key: keyof Counters; label: TKey; icon: typeof Images; tone: string }[] = [
  { key: "detected", label: "cDetected", icon: Images, tone: "text-sky-600 bg-sky-50 dark:text-sky-400 dark:bg-sky-500/10" },
  { key: "dated", label: "cDated", icon: CalendarCheck, tone: "text-emerald-600 bg-emerald-50 dark:text-emerald-400 dark:bg-emerald-500/10" },
  { key: "undated", label: "cUndated", icon: CalendarX, tone: "text-amber-600 bg-amber-50 dark:text-amber-400 dark:bg-amber-500/10" },
  { key: "duplicates", label: "cDuplicates", icon: Copy, tone: "text-violet-600 bg-violet-50 dark:text-violet-400 dark:bg-violet-500/10" },
  { key: "errors", label: "cErrors", icon: AlertTriangle, tone: "text-rose-600 bg-rose-50 dark:text-rose-400 dark:bg-rose-500/10" },
];

export function Dashboard({ progress, summary, running, rates, lang, t }: {
  progress: Progress | null; summary: Summary | null; running: boolean; rates: Rates;
  lang: "fr" | "en"; t: (k: TKey, v?: Record<string, string | number>) => string;
}) {
  const counters = summary?.counters ?? progress?.counters;
  const pct = summary && !running
    ? 100
    : progress && progress.total > 0
      ? Math.min(100, (progress.done / progress.total) * 100)
      : 0;
  const indeterminate = running && (!progress || progress.total === 0);
  const title = running
    ? t(phaseKey(progress?.phase ?? "scan"))
    : summary
      ? summary.cancelled ? t("cancelledTitle") : summary.dryRun ? t("dryDoneTitle") : t("doneTitle")
      : null;

  return (
    <div className="space-y-4">
      <div>
        <div className="mb-1.5 flex items-baseline justify-between gap-3">
          <span className="text-sm font-semibold text-stone-800 dark:text-stone-100">{title ?? " "}</span>
          <span className="font-mono text-xs tabular-nums text-stone-500 dark:text-stone-400">
            {progress && running && progress.total > 0 && `${fmtNum(progress.done, lang)} / ${fmtNum(progress.total, lang)}`}
            {summary && !running && t("doneIn", { t: formatDuration(summary.elapsedMs) })}
          </span>
        </div>
        <div className="h-3 overflow-hidden rounded-full bg-stone-200 dark:bg-stone-800" role="progressbar" aria-valuenow={Math.round(pct)} aria-valuemin={0} aria-valuemax={100}>
          <div
            className={`h-full rounded-full bg-gradient-to-r from-amber-400 to-rose-500 transition-[width] duration-300 ease-out ${indeterminate ? "w-1/3 animate-pulse" : ""}`}
            style={indeterminate ? undefined : { width: `${pct}%` }}
          />
        </div>
        <div className="mt-1.5 flex flex-wrap gap-x-4 gap-y-1 text-xs tabular-nums text-stone-500 dark:text-stone-400">
          {running && (
            <>
              <span>{rates.filesPerSec.toFixed(1)} {t("filesPerSec")}</span>
              <span>{(rates.bytesPerSec / 1048576).toFixed(1)} {t("mbPerSec")}</span>
              <span>{formatDuration(rates.etaMs)} {t("remaining")}</span>
              <span>{formatDuration(progress?.elapsedMs ?? 0)} {t("elapsed")}</span>
            </>
          )}
          {!running && summary && (
            <>
              <span>{formatBytes(summary.bytesTotal, lang)}</span>
              {summary.counters.thumbnails > 0 && <span>{t("thumbsNote", { n: summary.counters.thumbnails })}</span>}
            </>
          )}
        </div>
        {running && progress?.current && (
          <div className="mt-1 truncate font-mono text-[11px] text-stone-400 dark:text-stone-500" title={progress.current}>
            {baseName(progress.current)}
          </div>
        )}
      </div>
      <div className="grid grid-cols-5 gap-2">
        {TILES.map(({ key, label, icon: Icon, tone }) => (
          <div key={key} className="rounded-xl border border-stone-200 bg-white p-2.5 dark:border-stone-800 dark:bg-stone-900">
            <div className={`mb-1.5 inline-flex h-7 w-7 items-center justify-center rounded-lg ${tone}`}>
              <Icon className="h-4 w-4" />
            </div>
            <div className="text-xl font-bold tabular-nums text-stone-900 dark:text-white">{fmtNum(counters?.[key] ?? 0, lang)}</div>
            <div className="text-[11px] leading-tight text-stone-500 dark:text-stone-400">{t(label)}</div>
          </div>
        ))}
      </div>
    </div>
  );
}
