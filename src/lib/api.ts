// Pont typé vers le backend Tauri. Hors Tauri (navigateur), un mode démo
// rejoue un vrai résultat de tri pour les captures d'écran.
import type { Progress, SortOptions, Summary } from "./types";

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function startSort(options: SortOptions): Promise<Summary> {
  if (!isTauri) return demoRun(options);
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<Summary>("start_sort", { options });
}

export async function cancelSort(): Promise<void> {
  if (!isTauri) {
    demoCancelled = true;
    return;
  }
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("cancel_sort");
}

export async function pickFolder(title: string): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ directory: true, multiple: false, title });
  return typeof r === "string" ? r : null;
}

export async function isDirectory(path: string): Promise<boolean> {
  if (!isTauri) return true;
  const { invoke } = await import("@tauri-apps/api/core");
  const info = await invoke<{ exists: boolean; isDir: boolean }>("inspect_path", { path });
  return info.isDir;
}

export async function openFolder(path: string): Promise<void> {
  if (!isTauri) return;
  const { openPath } = await import("@tauri-apps/plugin-opener");
  await openPath(path);
}

type Unlisten = () => void;

export async function onProgress(cb: (p: Progress) => void): Promise<Unlisten> {
  if (!isTauri) {
    demoListener = cb;
    return () => (demoListener = null);
  }
  const { listen } = await import("@tauri-apps/api/event");
  return listen<Progress>("sort://progress", (e) => cb(e.payload));
}

export type DropEvent =
  | { type: "over"; x: number; y: number }
  | { type: "drop"; x: number; y: number; paths: string[] }
  | { type: "leave" };

/** Glisser-déposer natif (coordonnées physiques converties en CSS). */
export async function onFileDrop(cb: (e: DropEvent) => void): Promise<Unlisten> {
  if (!isTauri) return () => {};
  const { getCurrentWebview } = await import("@tauri-apps/api/webview");
  return getCurrentWebview().onDragDropEvent((event) => {
    const p = event.payload;
    const dpr = window.devicePixelRatio || 1;
    if (p.type === "over" || p.type === "enter") {
      cb({ type: "over", x: p.position.x / dpr, y: p.position.y / dpr });
    } else if (p.type === "drop") {
      cb({ type: "drop", x: p.position.x / dpr, y: p.position.y / dpr, paths: p.paths });
    } else {
      cb({ type: "leave" });
    }
  });
}

// ---------- Mode démo (navigateur uniquement) ----------
let demoListener: ((p: Progress) => void) | null = null;
let demoCancelled = false;

async function demoRun(options: SortOptions): Promise<Summary> {
  demoCancelled = false;
  const demo = (await import("./demo-summary.json")).default as unknown as Summary;
  const steps = 24;
  const total = demo.entries.length;
  for (let i = 1; i <= steps && !demoCancelled; i++) {
    await new Promise((r) => setTimeout(r, 60));
    const f = i / steps;
    demoListener?.({
      phase: f < 0.3 ? "analyze" : f < 0.45 ? "dedup" : "transfer",
      done: Math.round(total * f),
      total,
      bytesDone: Math.round(demo.bytesTotal * f),
      bytesTotal: demo.bytesTotal,
      elapsedMs: i * 60,
      current: demo.entries[Math.min(total - 1, Math.floor(total * f))]?.source ?? null,
      counters: Object.fromEntries(
        Object.entries(demo.counters).map(([k, v]) => [k, Math.round(v * f)]),
      ) as unknown as Summary["counters"],
    });
  }
  return { ...demo, dryRun: options.dryRun, cancelled: demoCancelled };
}
