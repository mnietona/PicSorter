import { FolderOpen, FolderInput, FolderOutput } from "lucide-react";
import type { TKey } from "../i18n";

export function FolderDrop({ zone, kind, value, hover, onBrowse, t, disabled }: {
  zone: string; kind: "source" | "destination"; value: string; hover: boolean;
  onBrowse: () => void; t: (k: TKey) => string; disabled?: boolean;
}) {
  const Icon = kind === "source" ? FolderInput : FolderOutput;
  return (
    <div
      data-dropzone={zone}
      className={`relative flex items-center gap-3 rounded-xl border-2 border-dashed p-3 transition ${
        hover
          ? "scale-[1.01] border-amber-500 bg-amber-50 dark:bg-amber-500/10"
          : value
            ? "border-emerald-300 bg-emerald-50/50 dark:border-emerald-700 dark:bg-emerald-500/5"
            : "border-stone-300 bg-stone-50 dark:border-stone-700 dark:bg-stone-800/40"
      }`}
    >
      <div className={`flex h-10 w-10 shrink-0 items-center justify-center rounded-lg ${value ? "bg-emerald-100 text-emerald-700 dark:bg-emerald-500/15 dark:text-emerald-400" : "bg-stone-200 text-stone-500 dark:bg-stone-700 dark:text-stone-300"}`}>
        <Icon className="h-5 w-5" />
      </div>
      <div className="min-w-0 flex-1">
        <div className="text-xs font-semibold uppercase tracking-wider text-stone-500 dark:text-stone-400">{t(kind)}</div>
        {value ? (
          <div className="truncate font-mono text-sm text-stone-800 dark:text-stone-100" title={value}>{value}</div>
        ) : (
          <div className="text-sm text-stone-500 dark:text-stone-400">
            {t("dropHere")} <span className="text-stone-400 dark:text-stone-500">· {t(kind === "source" ? "sourceHint" : "destinationHint")}</span>
          </div>
        )}
      </div>
      <button
        type="button"
        onClick={onBrowse}
        disabled={disabled}
        className="inline-flex shrink-0 items-center gap-1.5 rounded-lg border border-stone-300 bg-white px-3 py-1.5 text-xs font-medium text-stone-700 hover:bg-stone-100 disabled:opacity-50 dark:border-stone-600 dark:bg-stone-800 dark:text-stone-200 dark:hover:bg-stone-700"
      >
        <FolderOpen className="h-3.5 w-3.5" />
        {value ? t("change") : t("browse")}
      </button>
    </div>
  );
}
