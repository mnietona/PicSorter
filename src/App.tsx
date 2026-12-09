import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { FileSpreadsheet, FlaskConical, FolderTree, Languages, ListFilter, Moon, Play, SlidersHorizontal, Sparkles, Square, Sun, FolderOpen, Gauge } from "lucide-react";
import { cancelSort, isDirectory, isTauri, onFileDrop, onProgress, openFolder, pickFolder, startSort } from "./lib/api";
import { DEFAULT_OPTIONS, type Language, type Progress, type SortOptions, type Summary } from "./lib/types";
import { translate, type TKey } from "./i18n";
import { Card, Toggle } from "./components/ui";
import { PRESETS, PresetBar, type PresetId } from "./components/PresetBar";
import { FolderDrop } from "./components/FolderDrop";
import { OptionsPanel } from "./components/OptionsPanel";
import { Dashboard, type Rates } from "./components/Dashboard";
import { TreePreview } from "./components/TreePreview";
import { LogView } from "./components/LogView";

type Theme = "light" | "dark";

function load<T extends string>(key: string, allowed: readonly T[], fallback: T): T {
  try {
    const v = localStorage.getItem(key) as T | null;
    if (v && allowed.includes(v)) return v;
  } catch { /* stockage indisponible */ }
  return fallback;
}
function save(key: string, v: string) {
  try { localStorage.setItem(key, v); } catch { /* ignore */ }
}

const params = new URLSearchParams(window.location.search);

export default function App() {
  const [lang, setLang] = useState<Language>(() =>
    (params.get("lang") as Language) || load("ps.lang", ["fr", "en"] as const, navigator.language.startsWith("fr") ? "fr" : "en"));
  const [theme, setTheme] = useState<Theme>(() =>
    (params.get("theme") as Theme) || load("ps.theme", ["light", "dark"] as const, window.matchMedia?.("(prefers-color-scheme: dark)").matches ? "dark" : "light"));
  const [opts, setOpts] = useState<SortOptions>(DEFAULT_OPTIONS);
  const [preset, setPreset] = useState<PresetId | null>("hdd");
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [summary, setSummary] = useState<Summary | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<"tree" | "log">("tree");
  const [hoverZone, setHoverZone] = useState<string | null>(null);
  const [rates, setRates] = useState<Rates>({ filesPerSec: 0, bytesPerSec: 0, etaMs: NaN });
  const phaseStart = useRef<{ phase: string; t: number; done: number; bytes: number }>({ phase: "", t: 0, done: 0, bytes: 0 });

  const t = useCallback((k: TKey, v?: Record<string, string | number>) => translate(lang, k, v), [lang]);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", theme === "dark");
    document.documentElement.lang = lang;
    save("ps.theme", theme);
    save("ps.lang", lang);
  }, [theme, lang]);

  const set = useCallback((p: Partial<SortOptions>) => {
    setOpts((o) => ({ ...o, ...p }));
    setPreset(null);
  }, []);

  const applyPreset = (id: PresetId) => {
    setOpts((o) => ({ ...o, ...PRESETS[id] }));
    setPreset(id);
  };

  // Progression + vitesses lissées par phase
  useEffect(() => {
    let un: (() => void) | undefined;
    onProgress((p) => {
      setProgress(p);
      const ps = phaseStart.current;
      if (ps.phase !== p.phase) {
        phaseStart.current = { phase: p.phase, t: p.elapsedMs, done: p.done, bytes: p.bytesDone };
        return;
      }
      const dt = (p.elapsedMs - ps.t) / 1000;
      if (dt <= 0.2) return;
      const fps = (p.done - ps.done) / dt;
      const bps = (p.bytesDone - ps.bytes) / dt;
      const eta = p.bytesTotal > 0 && bps > 0
        ? ((p.bytesTotal - p.bytesDone) / bps) * 1000
        : fps > 0 && p.total > 0 ? ((p.total - p.done) / fps) * 1000 : NaN;
      setRates({ filesPerSec: Math.max(0, fps), bytesPerSec: Math.max(0, bps), etaMs: eta });
    }).then((u) => (un = u));
    return () => un?.();
  }, []);

  // Glisser-déposer natif : la zone est déterminée par la position du curseur
  useEffect(() => {
    let un: (() => void) | undefined;
    const zoneAt = (x: number, y: number) =>
      (document.elementFromPoint(x, y)?.closest("[data-dropzone]") as HTMLElement | null)?.dataset.dropzone ?? null;
    onFileDrop(async (e) => {
      if (e.type === "leave") return setHoverZone(null);
      const zone = zoneAt(e.x, e.y);
      if (e.type === "over") return setHoverZone(zone);
      setHoverZone(null);
      const path = e.paths[0];
      if (!zone || !path || running) return;
      if (!(await isDirectory(path))) return setError(t("notAFolder"));
      setError(null);
      set(zone === "source" ? { source: path } : { destination: path });
    }).then((u) => (un = u));
    return () => un?.();
  }, [running, set, t]);

  const browse = async (kind: "source" | "destination") => {
    const p = await pickFolder(t(kind));
    if (p) setOpts((o) => ({ ...o, [kind]: p }));
  };

  const run = async (dry: boolean) => {
    setError(null);
    setSummary(null);
    setProgress(null);
    setRates({ filesPerSec: 0, bytesPerSec: 0, etaMs: NaN });
    phaseStart.current = { phase: "", t: 0, done: 0, bytes: 0 };
    setRunning(true);
    try {
      const s = await startSort({ ...opts, dryRun: dry, language: lang });
      setSummary(s);
    } catch (e) {
      setError(String(e));
    } finally {
      setRunning(false);
    }
  };

  // Démo navigateur (captures d'écran) : ?demo=1 lance un tri rejoué
  useEffect(() => {
    if (!isTauri && params.get("demo")) {
      setOpts((o) => ({ ...o, source: "/Volumes/VIEUX_DISQUE/Photos", destination: "/Users/moi/Images/PicSorter" }));
      void run(false);
      if (params.get("tab") === "log") setTab("log");
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const canRun = !!opts.source && !!opts.destination && !running;
  const status = useMemo(() => (opts.source && opts.destination ? t("ready") : t("idle")), [opts, t]);

  return (
    <div className="flex h-screen flex-col bg-gradient-to-br from-amber-50 via-stone-50 to-rose-50 text-stone-900 dark:from-stone-950 dark:via-stone-950 dark:to-stone-900 dark:text-stone-100">
      <header className="flex items-center gap-3 border-b border-stone-200/70 px-6 py-3 backdrop-blur dark:border-stone-800">
        <img src="/icon.svg" alt="" className="h-9 w-9" />
        <div>
          <h1 className="text-lg font-bold tracking-tight">PicSorter</h1>
          <p className="text-xs text-stone-500 dark:text-stone-400">{t("tagline")}</p>
        </div>
        <div className="ml-auto flex items-center gap-2">
          <button type="button" onClick={() => setLang(lang === "fr" ? "en" : "fr")}
            className="inline-flex items-center gap-1.5 rounded-lg border border-stone-200 bg-white px-2.5 py-1.5 text-xs font-semibold hover:bg-stone-100 dark:border-stone-700 dark:bg-stone-900 dark:hover:bg-stone-800"
            aria-label="Language">
            <Languages className="h-4 w-4" /> {lang === "fr" ? "FR" : "EN"}
          </button>
          <button type="button" onClick={() => setTheme(theme === "dark" ? "light" : "dark")}
            className="inline-flex items-center gap-1.5 rounded-lg border border-stone-200 bg-white px-2.5 py-1.5 text-xs font-semibold hover:bg-stone-100 dark:border-stone-700 dark:bg-stone-900 dark:hover:bg-stone-800"
            aria-label={t("theme")}>
            {theme === "dark" ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
            {theme === "dark" ? t("light") : t("dark")}
          </button>
        </div>
      </header>

      {!isTauri && (
        <div className="bg-amber-100 px-6 py-1 text-center text-[11px] text-amber-800 dark:bg-amber-500/10 dark:text-amber-300">{t("demoBanner")}</div>
      )}

      <main className="grid min-h-0 flex-1 grid-cols-[minmax(380px,440px)_1fr] gap-4 p-4">
        <div className="flex min-h-0 flex-col gap-4 overflow-y-auto pr-1">
          <Card title={t("presets")} icon={<Sparkles className="h-4 w-4" />}>
            <PresetBar active={preset} onPick={applyPreset} t={t} disabled={running} />
          </Card>
          <Card>
            <div className="space-y-2.5">
              <FolderDrop zone="source" kind="source" value={opts.source} hover={hoverZone === "source"} onBrowse={() => browse("source")} t={t} disabled={running} />
              <FolderDrop zone="destination" kind="destination" value={opts.destination} hover={hoverZone === "destination"} onBrowse={() => browse("destination")} t={t} disabled={running} />
            </div>
          </Card>
          <Card title={t("options")} icon={<SlidersHorizontal className="h-4 w-4" />}>
            <OptionsPanel o={opts} set={set} t={t} disabled={running} />
          </Card>
        </div>

        <div className="flex min-h-0 flex-col gap-4">
          <Card title={t("dashboard")} icon={<Gauge className="h-4 w-4" />}>
            <Dashboard progress={progress} summary={summary} running={running} rates={rates} lang={lang} t={t} />
            <div className="mt-4 flex flex-wrap items-center gap-3 border-t border-stone-200 pt-4 dark:border-stone-800">
              {running ? (
                <button type="button" onClick={() => cancelSort()}
                  className="inline-flex items-center gap-2 rounded-xl bg-rose-600 px-5 py-2.5 text-sm font-semibold text-white shadow hover:bg-rose-700">
                  <Square className="h-4 w-4" /> {t("stop")}
                </button>
              ) : (
                <>
                  <button type="button" disabled={!canRun} onClick={() => run(opts.dryRun)}
                    className="inline-flex items-center gap-2 rounded-xl bg-gradient-to-r from-amber-500 to-rose-500 px-5 py-2.5 text-sm font-semibold text-white shadow-md transition hover:brightness-105 disabled:cursor-not-allowed disabled:opacity-40">
                    {opts.dryRun ? <FlaskConical className="h-4 w-4" /> : <Play className="h-4 w-4" />}
                    {opts.dryRun ? t("startDry") : t("start")}
                  </button>
                  <div className="max-w-xs">
                    <Toggle checked={opts.dryRun} onChange={(dryRun) => setOpts((o) => ({ ...o, dryRun }))} label={t("dryRun")} desc={t("dryRunDesc")} />
                  </div>
                </>
              )}
              {summary && !running && !summary.dryRun && (
                <div className="ml-auto flex gap-2">
                  <button type="button" onClick={() => openFolder(summary.destination)}
                    className="inline-flex items-center gap-1.5 rounded-lg border border-emerald-300 bg-emerald-50 px-3 py-2 text-xs font-semibold text-emerald-800 hover:bg-emerald-100 dark:border-emerald-700 dark:bg-emerald-500/10 dark:text-emerald-300">
                    <FolderOpen className="h-4 w-4" /> {t("openSorted")}
                  </button>
                  {summary.reportPath && (
                    <button type="button" onClick={() => openFolder(summary.reportPath!)}
                      className="inline-flex items-center gap-1.5 rounded-lg border border-stone-300 bg-white px-3 py-2 text-xs font-semibold hover:bg-stone-100 dark:border-stone-700 dark:bg-stone-900 dark:hover:bg-stone-800">
                      <FileSpreadsheet className="h-4 w-4" /> {t("openReport")}
                    </button>
                  )}
                </div>
              )}
              {!running && !summary && <span className="ml-auto text-xs text-stone-500 dark:text-stone-400">{status}</span>}
            </div>
            {error && (
              <div role="alert" className="mt-3 rounded-lg border border-rose-200 bg-rose-50 px-3 py-2 text-sm text-rose-800 dark:border-rose-800 dark:bg-rose-500/10 dark:text-rose-300">
                <strong>{t("errorTitle")} : </strong>{error}
              </div>
            )}
          </Card>

          <Card className="flex min-h-0 flex-1 flex-col">
            <div className="mb-3 flex gap-1 border-b border-stone-200 dark:border-stone-800">
              {([["tree", "tabTree", FolderTree], ["log", "tabLog", ListFilter]] as const).map(([id, label, Icon]) => (
                <button key={id} type="button" onClick={() => setTab(id)}
                  className={`-mb-px inline-flex items-center gap-1.5 border-b-2 px-3 py-2 text-sm font-medium transition ${
                    tab === id ? "border-amber-500 text-stone-900 dark:text-white" : "border-transparent text-stone-500 hover:text-stone-800 dark:text-stone-400 dark:hover:text-stone-200"}`}>
                  <Icon className="h-4 w-4" /> {t(label)}
                </button>
              ))}
            </div>
            <div className="min-h-0 flex-1 overflow-auto">
              {summary ? (
                tab === "tree"
                  ? <TreePreview key={summary.destination + summary.elapsedMs} entries={summary.entries} rootLabel={summary.destination} lang={lang} />
                  : <LogView entries={summary.entries} t={t} lang={lang} />
              ) : (
                <div className="flex h-full items-center justify-center text-sm text-stone-400">{t("noResult")}</div>
              )}
            </div>
          </Card>
        </div>
      </main>
    </div>
  );
}
