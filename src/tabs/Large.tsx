import { useState } from "react";
import { api, folderOf, formatBytes, formatDate, trashName, type CleanResult, type FileInfo } from "../api";
import { ActionBar, ConfirmModal, Empty, FolderPicker, ResultBanner, ScanProgress } from "../ui";

const SIZES = [50, 100, 250, 500, 1000];
const AGES = [
  { v: 0, label: "Any age" },
  { v: 30, label: "Not changed in 1 month" },
  { v: 90, label: "Not changed in 3 months" },
  { v: 180, label: "Not changed in 6 months" },
  { v: 365, label: "Not changed in 1 year" },
];

export function Large({ defaultRoots, onCleaned }: { defaultRoots: string[]; onCleaned: () => void }) {
  const [roots, setRoots] = useState(defaultRoots);
  const [minMb, setMinMb] = useState(100);
  const [minAge, setMinAge] = useState(0);
  const [files, setFiles] = useState<FileInfo[] | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [result, setResult] = useState<CleanResult | null>(null);
  const [error, setError] = useState("");

  const scan = async () => {
    setBusy(true);
    setError("");
    try {
      setFiles(await api.scanLarge(roots, minMb, minAge));
      setSelected(new Set()); // you pick; nothing is preselected here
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
      setFiles((f) => f?.filter((x) => !selected.has(x.path) || r.failed.some((m) => m.startsWith(x.path))) ?? null);
      setSelected(new Set());
      onCleaned();
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  };

  const chosen = files?.filter((f) => selected.has(f.path)) ?? [];
  const bytes = chosen.reduce((s, f) => s + f.size, 0);
  const toggle = (p: string) => {
    const n = new Set(selected);
    n.has(p) ? n.delete(p) : n.add(p);
    setSelected(n);
  };

  return (
    <section className="tab">
      <header className="tab-header">
        <div>
          <h2>Large &amp; old files</h2>
          <p className="muted">Your biggest files. App data and hidden folders are skipped.</p>
        </div>
        <button className="btn" onClick={scan} disabled={busy || roots.length === 0}>
          {files ? "Rescan" : "Scan"}
        </button>
      </header>

      <div className="controls">
        <FolderPicker folders={roots} onChange={setRoots} />
        <div className="selects">
          <select value={minMb} onChange={(e) => setMinMb(+e.target.value)}>
            {SIZES.map((s) => (
              <option key={s} value={s}>
                Bigger than {s >= 1000 ? `${s / 1000} GB` : `${s} MB`}
              </option>
            ))}
          </select>
          <select value={minAge} onChange={(e) => setMinAge(+e.target.value)}>
            {AGES.map((a) => (
              <option key={a.v} value={a.v}>
                {a.label}
              </option>
            ))}
          </select>
        </div>
      </div>

      {result && <ResultBanner result={result} onClose={() => setResult(null)} />}
      {error && <div className="error">{error}</div>}

      <div className="tab-body">
        {busy ? (
          <ScanProgress />
        ) : !files ? (
          <Empty>Pick folders and a size, then click Scan.</Empty>
        ) : files.length === 0 ? (
          <Empty>No files match. Try a smaller size or a different age.</Empty>
        ) : (
          <table className="files">
            <thead>
              <tr>
                <th />
                <th>Name</th>
                <th>Modified</th>
                <th className="num">Size</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {files.map((f) => (
                <tr key={f.path} className={selected.has(f.path) ? "sel" : ""} onClick={() => toggle(f.path)}>
                  <td>
                    <input type="checkbox" checked={selected.has(f.path)} readOnly />
                  </td>
                  <td>
                    <div className="row-title">{f.name}</div>
                    <div className="muted small path">{folderOf(f.path)}</div>
                  </td>
                  <td className="muted small">{formatDate(f.modified)}</td>
                  <td className="num">{formatBytes(f.size)}</td>
                  <td>
                    <button
                      className="link"
                      onClick={(e) => {
                        e.stopPropagation();
                        api.reveal(f.path);
                      }}
                    >
                      Show
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      {files && files.length > 0 && <ActionBar count={chosen.length} noun="file" bytes={bytes} busy={busy} onClick={() => setConfirm(true)} />}

      {confirm && (
        <ConfirmModal
          title={`Move ${chosen.length} file${chosen.length === 1 ? "" : "s"} to the ${trashName()}?`}
          body={
            <ul className="confirm-list">
              {chosen.slice(0, 8).map((f) => (
                <li key={f.path}>
                  {f.name} <span className="muted">({formatBytes(f.size)})</span>
                </li>
              ))}
              {chosen.length > 8 && <li className="muted">…and {chosen.length - 8} more</li>}
            </ul>
          }
          confirmLabel={`Move to ${trashName()}`}
          onConfirm={trash}
          onCancel={() => setConfirm(false)}
        />
      )}
    </section>
  );
}
