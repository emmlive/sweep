import { useState } from "react";
import { api, folderOf, formatBytes, formatDate, trashName, type CleanResult, type DupeGroup } from "../api";
import { ActionBar, ConfirmModal, Empty, FolderPicker, ResultBanner, ScanProgress } from "../ui";

const MIN_SIZES = [
  { v: 1, label: "Any size" },
  { v: 100, label: "Bigger than 100 KB" },
  { v: 1024, label: "Bigger than 1 MB" },
  { v: 10240, label: "Bigger than 10 MB" },
];

/** Selects every copy except the oldest in each group. */
const extrasOf = (groups: DupeGroup[]) => new Set(groups.flatMap((g) => g.files.slice(1).map((f) => f.path)));

export function Duplicates({ defaultRoots, onCleaned }: { defaultRoots: string[]; onCleaned: () => void }) {
  const [roots, setRoots] = useState(defaultRoots);
  const [minKb, setMinKb] = useState(1024);
  const [groups, setGroups] = useState<DupeGroup[] | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [result, setResult] = useState<CleanResult | null>(null);
  const [error, setError] = useState("");

  const scan = async () => {
    setBusy(true);
    setError("");
    try {
      const g = await api.scanDuplicates(roots, minKb);
      setGroups(g);
      setSelected(extrasOf(g));
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  };

  const trash = async () => {
    setConfirm(false);
    setBusy(true);
    try {
      const r = await api.trashFiles([...selected]);
      setResult(r);
      const failed = (p: string) => r.failed.some((m) => m.startsWith(p));
      setGroups(
        (gs) =>
          gs
            ?.map((g) => ({ ...g, files: g.files.filter((f) => !selected.has(f.path) || failed(f.path)) }))
            .filter((g) => g.files.length > 1) ?? null,
      );
      setSelected(new Set());
      onCleaned();
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  };

  // Every group must keep at least one copy: the last unchecked file can't be checked.
  const toggle = (g: DupeGroup, p: string) => {
    const n = new Set(selected);
    if (n.has(p)) n.delete(p);
    else if (g.files.filter((f) => !n.has(f.path)).length > 1) n.add(p);
    setSelected(n);
  };

  const chosen = groups?.flatMap((g) => g.files).filter((f) => selected.has(f.path)) ?? [];
  const bytes = chosen.reduce((s, f) => s + f.size, 0);
  const wasted = groups?.reduce((s, g) => s + g.size * (g.files.length - 1), 0) ?? 0;

  return (
    <section className="tab">
      <header className="tab-header">
        <div>
          <h2>Duplicate files</h2>
          <p className="muted">Exact copies, matched by content, not by name. The oldest copy is kept by default.</p>
        </div>
        <button className="btn" onClick={scan} disabled={busy || roots.length === 0}>
          {groups ? "Rescan" : "Scan"}
        </button>
      </header>

      <div className="controls">
        <FolderPicker folders={roots} onChange={setRoots} />
        <div className="selects">
          <select value={minKb} onChange={(e) => setMinKb(+e.target.value)}>
            {MIN_SIZES.map((s) => (
              <option key={s.v} value={s.v}>
                {s.label}
              </option>
            ))}
          </select>
          {groups && groups.length > 0 && (
            <>
              <button className="btn small" onClick={() => setSelected(extrasOf(groups))}>
                Keep oldest
              </button>
              <button className="btn small" onClick={() => setSelected(new Set())}>
                Clear
              </button>
            </>
          )}
        </div>
      </div>

      {result && <ResultBanner result={result} onClose={() => setResult(null)} />}
      {error && <div className="error">{error}</div>}

      <div className="tab-body">
        {busy ? (
          <ScanProgress />
        ) : !groups ? (
          <Empty>Pick folders, then click Scan. Big folders can take a minute.</Empty>
        ) : groups.length === 0 ? (
          <Empty>No duplicates found.</Empty>
        ) : (
          <>
            <p className="muted small summary">
              {groups.length.toLocaleString()} sets of duplicates · {formatBytes(wasted)} in extra copies
            </p>
            {groups.map((g) => (
              <div key={g.files[0].path} className="dupe-group">
                <div className="dupe-head">
                  <span>{g.files[0].name}</span>
                  <span className="muted small">
                    {g.files.length} copies · {formatBytes(g.size)} each
                  </span>
                </div>
                {g.files.map((f, i) => {
                  const isSel = selected.has(f.path);
                  const lastKept = !isSel && g.files.filter((x) => !selected.has(x.path)).length === 1;
                  return (
                    <label key={f.path} className={`row ${isSel ? "sel" : ""}`}>
                      <input type="checkbox" checked={isSel} disabled={lastKept} onChange={() => toggle(g, f.path)} />
                      <div className="row-main">
                        <div className="small path">{folderOf(f.path)}</div>
                        <div className="muted small">
                          Modified {formatDate(f.modified)}
                          {i === 0 && " · oldest"}
                          {lastKept && " · kept"}
                        </div>
                      </div>
                      <button
                        className="link"
                        onClick={(e) => {
                          e.preventDefault();
                          api.reveal(f.path);
                        }}
                      >
                        Show
                      </button>
                    </label>
                  );
                })}
              </div>
            ))}
          </>
        )}
      </div>

      {groups && groups.length > 0 && <ActionBar count={chosen.length} noun="file" bytes={bytes} busy={busy} onClick={() => setConfirm(true)} />}

      {confirm && (
        <ConfirmModal
          title={`Move ${chosen.length} duplicate${chosen.length === 1 ? "" : "s"} to the ${trashName()}?`}
          body={<p>At least one copy of every file is kept. You can restore anything from the {trashName()}.</p>}
          confirmLabel={`Move to ${trashName()}`}
          onConfirm={trash}
          onCancel={() => setConfirm(false)}
        />
      )}
    </section>
  );
}
