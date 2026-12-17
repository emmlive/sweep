import { useEffect, useState } from "react";
import { api, isMac, type StartupItem } from "../api";
import { Empty, ScanProgress } from "../ui";

export function Startup() {
  const [items, setItems] = useState<StartupItem[] | null>(null);
  const [error, setError] = useState("");
  const [pending, setPending] = useState<string | null>(null);

  const load = async () => {
    setError("");
    try {
      setItems(await api.listStartup());
    } catch (e) {
      setError(String(e));
    }
  };
  useEffect(() => {
    load();
  }, []);

  const toggle = async (it: StartupItem) => {
    setPending(it.id);
    setError("");
    try {
      await api.setStartupEnabled(it.id, !it.enabled);
      setItems((xs) => xs?.map((x) => (x.id === it.id ? { ...x, enabled: !x.enabled } : x)) ?? null);
    } catch (e) {
      setError(String(e));
    }
    setPending(null);
  };

  const sorted = [...(items ?? [])].sort((a, b) => Number(b.can_toggle) - Number(a.can_toggle) || a.name.localeCompare(b.name));

  return (
    <section className="tab">
      <header className="tab-header">
        <div>
          <h2>Startup apps</h2>
          <p className="muted">
            Programs that launch when you sign in. Turning one off doesn't uninstall it, and you can turn it back on anytime.
          </p>
        </div>
        <div className="header-actions">
          <button className="btn" onClick={() => api.openStartupSettings()}>
            {isMac() ? "Open Login Items settings" : "Open Windows Startup settings"}
          </button>
          <button className="btn" onClick={load}>
            Refresh
          </button>
        </div>
      </header>

      {error && <div className="error">{error}</div>}
      {isMac() && (
        <p className="muted small note">
          Apps added under System Settings → Login Items don't show up here; use the button above to manage those.
        </p>
      )}

      <div className="tab-body">
        {!items ? (
          <ScanProgress />
        ) : items.length === 0 ? (
          <Empty>No startup items found.</Empty>
        ) : (
          sorted.map((it) => (
            <div key={it.id} className={`row ${it.enabled ? "" : "off"}`}>
              <div className="row-main">
                <div className="row-title">
                  {it.name} <span className="badge">{it.location}</span>
                </div>
                <div className="muted small path" title={it.command}>
                  {it.command || "—"}
                </div>
              </div>
              {it.can_toggle ? (
                <button
                  className={`switch ${it.enabled ? "on" : ""}`}
                  role="switch"
                  aria-checked={it.enabled}
                  aria-label={`${it.enabled ? "Disable" : "Enable"} ${it.name}`}
                  disabled={pending === it.id}
                  onClick={() => toggle(it)}
                >
                  <span />
                </button>
              ) : (
                <span className="muted small" title="System-wide items need admin rights">
                  {it.enabled ? "On" : "Off"} · admin
                </span>
              )}
            </div>
          ))
        )}
      </div>
    </section>
  );
}
