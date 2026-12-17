import { useMemo, useState } from "react";
import { api, formatBytes, trashName, type CleanResult, type JunkCategory } from "../api";
import { ActionBar, ConfirmModal, Empty, ResultBanner, ScanProgress } from "../ui";

export function Junk({ onCleaned }: { onCleaned: () => void }) {
  const [cats, setCats] = useState<JunkCategory[] | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [result, setResult] = useState<CleanResult | null>(null);
  const [error, setError] = useState("");

  const scan = async () => {
    setBusy(true);
    setError("");
    try {
      const c = await api.scanJunk();
      setCats(c);
      // System-wide temp often needs admin rights, so it starts unchecked.
      setSelected(new Set(c.filter((x) => x.id !== "windows_temp").map((x) => x.id)));
    } catch (e) {
      setError(String(e));
    }
    setBusy(false);
  };

  const clean = async () => {
    setConfirm(false);
    setBusy(true);
    try {
      setResult(await api.cleanJunk([...selected]));
      onCleaned();
      await scan();
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };

  const groups = useMemo(() => {
    const m = new Map<string, JunkCategory[]>();
    cats?.forEach((c) => m.set(c.group, [...(m.get(c.group) ?? []), c]));
    return [...m.entries()];
  }, [cats]);

  const chosen = cats?.filter((c) => selected.has(c.id)) ?? [];
  const bytes = chosen.reduce((s, c) => s + c.size, 0);
  const toggle = (id: string) => {
    const n = new Set(selected);
    n.has(id) ? n.delete(id) : n.add(id);
    setSelected(n);
  };

  return (
    <section className="tab">
      <header className="tab-header">
        <div>
          <h2>Temp &amp; cache files</h2>
          <p className="muted">Files apps recreate on their own. Temp files newer than 24 hours are left alone.</p>
        </div>
        <button className="btn" onClick={scan} disabled={busy}>
          {cats ? "Rescan" : "Scan"}
        </button>
      </header>

      {result && <ResultBanner result={result} onClose={() => setResult(null)} />}
      {error && <div className="error">{error}</div>}

      <div className="tab-body">
        {busy ? (
          <ScanProgress />
        ) : !cats ? (
          <Empty>Click Scan to see how much space temp and cache files are using.</Empty>
        ) : cats.length === 0 ? (
          <Empty>All clean, nothing to remove.</Empty>
        ) : (
          groups.map(([group, items]) => (
            <div key={group} className="group">
              <h4>{group}</h4>
              {items.map((c) => (
                <label key={c.id} className="row">
                  <input type="checkbox" checked={selected.has(c.id)} onChange={() => toggle(c.id)} />
                  <div className="row-main">
                    <div className="row-title">{c.label}</div>
                    <div className="muted small">
                      {c.hint} · {c.files.toLocaleString()} files
                    </div>
                  </div>
                  <div className="size">{formatBytes(c.size)}</div>
                </label>
              ))}
            </div>
          ))
        )}
      </div>

      {cats && cats.length > 0 && <ActionBar count={chosen.length} noun="category" plural="categories" bytes={bytes} busy={busy} onClick={() => setConfirm(true)} />}

      {confirm && (
        <ConfirmModal
          title={`Move ${formatBytes(bytes)} to the ${trashName()}?`}
          body={
            <>
              <p>{chosen.map((c) => c.label).join(", ")}</p>
              <p className="muted">Close your browsers first so their caches aren't in use. Anything in use is skipped automatically.</p>
            </>
          }
          confirmLabel={`Move to ${trashName()}`}
          onConfirm={clean}
          onCancel={() => setConfirm(false)}
        />
      )}
    </section>
  );
}
