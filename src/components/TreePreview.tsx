import { useMemo, useState } from "react";
import { ChevronRight, FileImage, FileVideo, Folder, FolderOpen } from "lucide-react";
import type { LogEntry } from "../lib/types";
import { fmtNum } from "../lib/format";

interface Node {
  name: string;
  path: string;
  count: number;
  children: Map<string, Node>;
  files: { name: string; video: boolean }[];
}

function build(entries: LogEntry[]): Node {
  const root: Node = { name: "", path: "", count: 0, children: new Map(), files: [] };
  for (const e of entries) {
    if (!e.relative) continue;
    const parts = e.relative.split("/");
    const file = parts.pop()!;
    let n = root;
    n.count++;
    for (const p of parts) {
      let c = n.children.get(p);
      if (!c) {
        c = { name: p, path: n.path ? `${n.path}/${p}` : p, count: 0, children: new Map(), files: [] };
        n.children.set(p, c);
      }
      c.count++;
      n = c;
    }
    n.files.push({ name: file, video: e.mediaType === "video" });
  }
  return root;
}

const sortNodes = (a: Node, b: Node) => {
  const sa = a.name.startsWith("_") ? 1 : 0;
  const sb = b.name.startsWith("_") ? 1 : 0;
  return sa - sb || a.name.localeCompare(b.name, undefined, { numeric: true });
};

const MAX_FILES = 50;

function NodeView({ node, depth, open, toggle, lang }: {
  node: Node; depth: number; open: Set<string>; toggle: (p: string) => void; lang: "fr" | "en";
}) {
  const isOpen = open.has(node.path);
  const special = node.name.startsWith("_");
  return (
    <li>
      <button
        type="button"
        onClick={() => toggle(node.path)}
        className="flex w-full items-center gap-1.5 rounded-md px-1.5 py-1 text-left text-sm hover:bg-stone-100 dark:hover:bg-stone-800"
        style={{ paddingLeft: depth * 16 + 6 }}
      >
        <ChevronRight className={`h-3.5 w-3.5 shrink-0 text-stone-400 transition ${isOpen ? "rotate-90" : ""}`} />
        {isOpen ? <FolderOpen className={`h-4 w-4 shrink-0 ${special ? "text-stone-400" : "text-amber-500"}`} />
          : <Folder className={`h-4 w-4 shrink-0 ${special ? "text-stone-400" : "text-amber-500"}`} />}
        <span className={`truncate ${special ? "text-stone-500 dark:text-stone-400" : "font-medium text-stone-800 dark:text-stone-100"}`}>{node.name}</span>
        <span className="ml-auto rounded-full bg-stone-100 px-2 py-0.5 text-[11px] font-semibold tabular-nums text-stone-600 dark:bg-stone-800 dark:text-stone-300">
          {fmtNum(node.count, lang)}
        </span>
      </button>
      {isOpen && (
        <ul>
          {[...node.children.values()].sort(sortNodes).map((c) => (
            <NodeView key={c.path} node={c} depth={depth + 1} open={open} toggle={toggle} lang={lang} />
          ))}
          {node.files.slice(0, MAX_FILES).map((f, i) => (
            <li key={i} className="flex items-center gap-1.5 py-0.5 font-mono text-xs text-stone-500 dark:text-stone-400" style={{ paddingLeft: (depth + 1) * 16 + 26 }}>
              {f.video ? <FileVideo className="h-3.5 w-3.5 text-sky-500" /> : <FileImage className="h-3.5 w-3.5 text-emerald-500" />}
              <span className="truncate">{f.name}</span>
            </li>
          ))}
          {node.files.length > MAX_FILES && (
            <li className="py-0.5 text-xs italic text-stone-400" style={{ paddingLeft: (depth + 1) * 16 + 26 }}>
              … +{fmtNum(node.files.length - MAX_FILES, lang)}
            </li>
          )}
        </ul>
      )}
    </li>
  );
}

export function TreePreview({ entries, rootLabel, lang }: { entries: LogEntry[]; rootLabel: string; lang: "fr" | "en" }) {
  const root = useMemo(() => build(entries), [entries]);
  const [open, setOpen] = useState<Set<string>>(() => {
    const s = new Set<string>([""]);
    for (const c of root.children.values()) if (!c.name.startsWith("_")) s.add(c.path);
    return s;
  });
  const toggle = (p: string) =>
    setOpen((prev) => {
      const n = new Set(prev);
      if (n.has(p)) n.delete(p);
      else n.add(p);
      return n;
    });
  return (
    <ul className="select-none">
      <NodeView node={{ ...root, name: rootLabel }} depth={0} open={open} toggle={toggle} lang={lang} />
    </ul>
  );
}
