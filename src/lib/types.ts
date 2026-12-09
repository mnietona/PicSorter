// Miroir des types Rust (src-tauri/src/engine/types.rs & options.rs).
export type TransferMode = "copy" | "move";
export type FolderLayout = "yearMonthName" | "yearMonth" | "year";
export type SetAside = "isolate" | "ignore";
export type Language = "fr" | "en";

export interface SortOptions {
  source: string;
  destination: string;
  transfer: TransferMode;
  dryRun: boolean;
  layout: FolderLayout;
  rename: boolean;
  duplicates: SetAside;
  thumbnailFilter: boolean;
  thumbnails: SetAside;
  thumbnailMaxKb: number;
  useSidecars: boolean;
  useFilenameDates: boolean;
  language: Language;
}

export type MediaType = "image" | "video";
export type DateSource = "exif" | "videoMetadata" | "takeoutJson" | "xmp" | "fileName" | "folderName" | "none";
export type Status = "dated" | "undated" | "duplicate" | "thumbnail" | "error";
export type Phase = "scan" | "analyze" | "dedup" | "transfer" | "report" | "done";

export interface Counters {
  detected: number;
  dated: number;
  undated: number;
  duplicates: number;
  thumbnails: number;
  errors: number;
  skipped: number;
}

export interface Progress {
  phase: Phase;
  done: number;
  total: number;
  bytesDone: number;
  bytesTotal: number;
  elapsedMs: number;
  current: string | null;
  counters: Counters;
}

export interface LogEntry {
  source: string;
  destination: string | null;
  relative: string | null;
  mediaType: MediaType | null;
  size: number;
  date: string | null;
  dateSource: DateSource;
  hash: string | null;
  status: Status;
  duplicateOf: string | null;
  message: string | null;
}

export interface Summary {
  source: string;
  destination: string;
  dryRun: boolean;
  cancelled: boolean;
  elapsedMs: number;
  bytesTotal: number;
  counters: Counters;
  reportPath: string | null;
  entries: LogEntry[];
}

export const EMPTY_COUNTERS: Counters = {
  detected: 0, dated: 0, undated: 0, duplicates: 0, thumbnails: 0, errors: 0, skipped: 0,
};

export const DEFAULT_OPTIONS: SortOptions = {
  source: "",
  destination: "",
  transfer: "copy",
  dryRun: false,
  layout: "yearMonthName",
  rename: true,
  duplicates: "isolate",
  thumbnailFilter: true,
  thumbnails: "isolate",
  thumbnailMaxKb: 15,
  useSidecars: true,
  useFilenameDates: true,
  language: "fr",
};
