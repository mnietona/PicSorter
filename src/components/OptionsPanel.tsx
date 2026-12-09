import type { SortOptions } from "../lib/types";
import type { TKey } from "../i18n";
import type { ReactNode } from "react";
import { Segmented, Toggle } from "./ui";

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="grid grid-cols-[110px_1fr] items-center gap-3">
      <span className="text-xs font-medium text-stone-600 dark:text-stone-300">{label}</span>
      {children}
    </div>
  );
}

export function OptionsPanel({ o, set, t, disabled }: {
  o: SortOptions; set: (p: Partial<SortOptions>) => void;
  t: (k: TKey, v?: Record<string, string | number>) => string; disabled?: boolean;
}) {
  return (
    <div className="space-y-3">
      <Row label={t("layout")}>
        <Segmented disabled={disabled} value={o.layout} onChange={(layout) => set({ layout })} options={[
          { value: "yearMonthName", label: t("layoutYearMonthName") },
          { value: "yearMonth", label: t("layoutYearMonth") },
          { value: "year", label: t("layoutYear") },
        ]} />
      </Row>
      <Row label={t("naming")}>
        <Segmented disabled={disabled} value={o.rename ? "r" : "k"} onChange={(v) => set({ rename: v === "r" })} options={[
          { value: "r", label: t("rename") },
          { value: "k", label: t("keepName") },
        ]} />
      </Row>
      <Row label={t("duplicates")}>
        <Segmented disabled={disabled} value={o.duplicates} onChange={(duplicates) => set({ duplicates })} options={[
          { value: "isolate", label: t("isolate") },
          { value: "ignore", label: t("ignore") },
        ]} />
      </Row>
      <Row label={t("transfer")}>
        <Segmented disabled={disabled} value={o.transfer} onChange={(transfer) => set({ transfer })} options={[
          { value: "copy", label: t("copy") },
          { value: "move", label: t("move") },
        ]} />
      </Row>
      {o.transfer === "move" && (
        <p className="ml-[122px] text-xs text-amber-700 dark:text-amber-400">{t("moveWarn")}</p>
      )}
      <div className="space-y-2.5 border-t border-stone-200 pt-3 dark:border-stone-800">
        <Toggle disabled={disabled} checked={o.thumbnailFilter} onChange={(thumbnailFilter) => set({ thumbnailFilter })}
          label={t("thumbFilter")} desc={t("thumbFilterDesc", { kb: o.thumbnailMaxKb })} />
        <Toggle disabled={disabled} checked={o.useSidecars} onChange={(useSidecars) => set({ useSidecars })} label={t("sidecars")} />
        <Toggle disabled={disabled} checked={o.useFilenameDates} onChange={(useFilenameDates) => set({ useFilenameDates })} label={t("filenameDates")} />
      </div>
    </div>
  );
}
