import { invoke } from "@tauri-apps/api/core";

export type DiskInfo = {
  total: number;
  available: number;
  platform: string;
  home: string;
  default_roots: string[];
  default_dupe_roots: string[];
};
export type JunkCategory = { id: string; label: string; group: string; hint: string; paths: string[]; size: number; files: number };
export type FileInfo = { path: string; name: string; size: number; modified: number };
export type DupeGroup = { size: number; files: FileInfo[] };
export type CleanResult = { trashed: number; freed: number; failed: string[] };
export type StartupItem = { id: string; name: string; command: string; location: string; enabled: boolean; can_toggle: boolean };
export type Progress = { phase: string; count: number; detail: string };

export const api = {
  diskInfo: () => invoke<DiskInfo>("disk_info"),
  scanJunk: () => invoke<JunkCategory[]>("scan_junk"),
  cleanJunk: (ids: string[]) => invoke<CleanResult>("clean_junk", { ids }),
  scanLarge: (roots: string[], minMb: number, minAgeDays: number) => invoke<FileInfo[]>("scan_large", { roots, minMb, minAgeDays }),
  scanDuplicates: (roots: string[], minKb: number) => invoke<DupeGroup[]>("scan_duplicates", { roots, minKb }),
  trashFiles: (paths: string[]) => invoke<CleanResult>("trash_files", { paths }),
  listStartup: () => invoke<StartupItem[]>("list_startup"),
  setStartupEnabled: (id: string, enabled: boolean) => invoke<void>("set_startup_enabled", { id, enabled }),
  openStartupSettings: () => invoke<void>("open_startup_settings"),
  reveal: (path: string) => invoke<void>("reveal", { path }),
};

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v >= 100 ? v.toFixed(0) : v.toFixed(1)} ${units[i]}`;
}

export function formatDate(unixSecs: number): string {
  if (!unixSecs) return "—";
  return new Date(unixSecs * 1000).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
}

export function folderOf(path: string): string {
  const i = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return i > 0 ? path.slice(0, i) : path;
}

export const isMac = () => navigator.userAgent.includes("Mac");
export const trashName = () => (isMac() ? "Trash" : "Recycle Bin");
