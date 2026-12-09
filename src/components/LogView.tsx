import { useMemo, useState } from "react";
import { ArrowRight, Search } from "lucide-react";
import type { LogEntry, Status } from "../lib/types";
import { sourceKey, statusKey, type TKey } from "../i18n";
import { baseName, fmtNum } from "../lib/format";

type Filter = "all" | "dated" | "undated" | "duplicate" | "error";

const FILTERS: { id: Filter; label: TKey }[] = [
  { id: "all", label: "filterAll" },
  { id: "dated", label: "filterDated" },
  { id: "undated", label: "filterUndated" },
  { id: "duplicate", label: "filterDuplicates" },
  { id: "error", label: "filterErrors" },
];

const BADGE: Record<Status, string> = {
  dated: "bg-emerald-100 text-emerald-800 dark:bg-emerald-500/15 dark:text-emerald-300",
  undated: "bg-amber-100 text-amber-800 dark:bg-amber-500/15 dark:text-amber-300",
  duplicate: "bg-violet-100 text-violet-800 dark:bg-violet-500/15 dark:text-violet-300",
  thumbnail: "bg-stone-200 text-stone-700 dark:bg-stone-700 dark:text-stone-300",
  error: "bg-rose-100 text-rose-800 dark:bg-rose-500/15 dark:text-rose-300",
};

const PAGE = 200;

export function LogView({ entries, t, lang }: {
  entries: LogEntry[]; t: (k: TKey, v?: Record<string, string | number>) => string; lang: "fr" | "en";
}) {
  const [filter, setFilter] = useState<Filter>("all");
  const [query, setQuery] = useState("");
  const [limit, setLimit] = useState(PAGE);

  const counts = useMemo(() => {
    const c: Record<Filter, number> = { all: entries.length, dated: 0, undated: 0, duplicate: 0, error: 0 };
    for (const e of entries) if (e.status in c) c[e.status as Filter]++;
    return c;
  }, [entries]);

  const rows = useMemo(() => {
    const q = query.trim().toLowerCase();
    return entries.filter(
      (e) =>
        (filter === "all" || e.status === filter) &&
        (!q || e.source.toLowerCase().includes(q) || (e.relative ?? "").toLowerCase().includes(q)),
    );
  }, [entries, filter, query]);

  return (
    <div className="flex h-full flex-col">
      <div className="mb-3 flex flex-wrap items-center gap-2">
        {FILTERS.map((f) => (
          <button
            key={f.id}
            type="button"
            onClick={() => { setFilter(f.id); setLimit(PAGE); }}
            className={`rounded-full px-3 py-1 text-xs font-medium transition ${
              filter === f.id
                ? "bg-stone-900 text-white dark:bg-white dark:text-stone-900"
                : "bg-stone-100 text-stone-600 hover:bg-stone-200 dark:bg-stone-800 dark:text-stone-300 dark:hover:bg-stone-700"
            }`}
          >
            {t(f.label)} <span className="ml-1 tabular-nums opacity-70">{fmtNum(counts[f.id], lang)}</span>
          </button>
        ))}
        <label className="relative ml-auto">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-stone-400" />
          <input
            value={query}
            onChange={(e) => { setQuery(e.target.value); setLimit(PAGE); }}
            placeholder={t("search")}
            className="w-52 rounded-lg border border-stone-200 bg-white py-1.5 pr-3 pl-8 text-xs text-stone-800 outline-none focus:border-amber-400 focus:ring-2 focus:ring-amber-200 dark:border-stone-700 dark:bg-stone-900 dark:text-stone-100 dark:focus:ring-amber-500/30"
          />
        </label>
      </div>
      <div className="min-h-0 flex-1 overflow-auto rounded-lg border border-stone-200 dark:border-stone-800">
        <table className="w-full text-left text-xs">
          <thead className="sticky top-0 bg-stone-50 text-stone-500 dark:bg-stone-900 dark:text-stone-400">
            <tr>
              <th className="px-3 py-2 font-medium">{t("colStatus")}</th>
              <th className="px-3 py-2 font-medium">{t("source")}</th>
              <th className="px-3 py-2 font-medium">{t("destination")}</th>
              <th className="px-3 py-2 font-medium">Date</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-stone-100 dark:divide-stone-800">
            {rows.slice(0, limit).map((e, i) => (
              <tr key={i} className="align-top hover:bg-stone-50 dark:hover:bg-stone-800/50">
                <td className="px-3 py-1.5">
                  <span className={`inline-block rounded-md px-1.5 py-0.5 text-[10px] font-semibold whitespace-nowrap ${BADGE[e.status]}`}>
                    {t(statusKey(e.status))}
                  </span>
                </td>
                <td className="max-w-[220px] px-3 py-1.5">
                  <div className="truncate font-mono text-stone-800 dark:text-stone-200" title={e.source}>{baseName(e.source)}</div>
                  {e.message && <div className={`truncate text-[11px] ${e.status === "error" ? "text-rose-600 dark:text-rose-400" : "text-stone-500 dark:text-stone-400"}`} title={e.message}>{e.message}</div>}
                </td>
                <td className="max-w-[260px] px-3 py-1.5">
                  {e.relative ? (
                    <div className="flex items-center gap-1 truncate font-mono text-stone-600 dark:text-stone-300" title={e.destination ?? ""}>
                      <ArrowRight className="h-3 w-3 shrink-0 text-stone-400" />
                      <span className="truncate">{e.relative}</span>
                    </div>
                  ) : (
                    <span className="text-stone-400 italic">{t("leftInPlace")}</span>
                  )}
                  {e.duplicateOf && (
                    <div className="truncate text-[11px] text-violet-600 dark:text-violet-400" title={e.duplicateOf}>
                      {t("dupOf")} {baseName(e.duplicateOf)}
                    </div>
                  )}
                </td>
                <td className="px-3 py-1.5 whitespace-nowrap">
                  <div className="tabular-nums text-stone-700 dark:text-stone-200">{e.date ?? "—"}</div>
                  <div className="text-[11px] text-stone-400">{t(sourceKey(e.dateSource))}</div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        {rows.length > limit && (
          <button
            type="button"
            onClick={() => setLimit((l) => l + PAGE)}
            className="w-full py-2 text-xs font-medium text-amber-700 hover:bg-amber-50 dark:text-amber-400 dark:hover:bg-amber-500/10"
          >
            {t("showMore", { n: fmtNum(Math.min(PAGE, rows.length - limit), lang) })}
          </button>
        )}
      </div>
    </div>
  );
}
