import { Camera, HardDrive, PackageOpen } from "lucide-react";
import type { SortOptions } from "../lib/types";
import type { TKey } from "../i18n";

export type PresetId = "hdd" | "takeout" | "camera";

export const PRESETS: Record<PresetId, Partial<SortOptions>> = {
  hdd: { thumbnailFilter: true, thumbnails: "isolate", duplicates: "isolate", useSidecars: true, useFilenameDates: true },
  takeout: { thumbnailFilter: false, duplicates: "isolate", useSidecars: true, useFilenameDates: true },
  camera: { thumbnailFilter: false, duplicates: "isolate", useSidecars: true, useFilenameDates: true, rename: true },
};

const ITEMS: { id: PresetId; icon: typeof HardDrive; title: TKey; desc: TKey }[] = [
  { id: "hdd", icon: HardDrive, title: "presetHdd", desc: "presetHddDesc" },
  { id: "takeout", icon: PackageOpen, title: "presetTakeout", desc: "presetTakeoutDesc" },
  { id: "camera", icon: Camera, title: "presetCamera", desc: "presetCameraDesc" },
];

export function PresetBar({ active, onPick, t, disabled }: {
  active: PresetId | null; onPick: (id: PresetId) => void; t: (k: TKey) => string; disabled?: boolean;
}) {
  return (
    <div className="grid grid-cols-3 gap-2">
      {ITEMS.map(({ id, icon: Icon, title, desc }) => {
        const on = active === id;
        return (
          <button
            key={id}
            type="button"
            disabled={disabled}
            onClick={() => onPick(id)}
            aria-pressed={on}
            className={`group rounded-xl border p-3 text-left transition disabled:opacity-50 ${
              on
                ? "border-amber-400 bg-amber-50 ring-2 ring-amber-300/50 dark:border-amber-500 dark:bg-amber-500/10"
                : "border-stone-200 bg-white hover:border-amber-300 hover:bg-amber-50/50 dark:border-stone-700 dark:bg-stone-900 dark:hover:border-amber-600"
            }`}
          >
            <Icon className={`mb-1.5 h-5 w-5 ${on ? "text-amber-600 dark:text-amber-400" : "text-stone-500 group-hover:text-amber-600"}`} />
            <div className="text-xs font-semibold text-stone-800 dark:text-stone-100">{t(title)}</div>
            <div className="mt-0.5 text-[11px] leading-snug text-stone-500 dark:text-stone-400">{t(desc)}</div>
          </button>
        );
      })}
    </div>
  );
}
