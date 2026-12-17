import { useCallback, useEffect, useState } from "react";
import { api, formatBytes, type DiskInfo } from "./api";
import { Junk } from "./tabs/Junk";
import { Large } from "./tabs/Large";
import { Duplicates } from "./tabs/Duplicates";
import { Startup } from "./tabs/Startup";

const TABS = [
  { id: "junk", label: "Temp & cache", icon: "✦" },
  { id: "large", label: "Large files", icon: "▤" },
  { id: "dupes", label: "Duplicates", icon: "⧉" },
  { id: "startup", label: "Startup apps", icon: "⏻" },
] as const;
type TabId = (typeof TABS)[number]["id"];

export default function App() {
  const [tab, setTab] = useState<TabId>("junk");
  const [disk, setDisk] = useState<DiskInfo | null>(null);
  const refreshDisk = useCallback(() => {
    api.diskInfo().then(setDisk).catch(() => {});
  }, []);
  useEffect(refreshDisk, [refreshDisk]);

  const used = disk && disk.total ? (disk.total - disk.available) / disk.total : 0;

  return (
    <div className="app">
      <nav className="sidebar">
        <div className="brand">
          <span className="logo">✦</span> Sweep
        </div>
        {TABS.map((t) => (
          <button key={t.id} className={`nav ${tab === t.id ? "active" : ""}`} onClick={() => setTab(t.id)}>
            <span className="nav-icon">{t.icon}</span>
            {t.label}
          </button>
        ))}
        {disk && disk.total > 0 && (
          <div className="disk">
            <div className="disk-bar">
              <div style={{ width: `${used * 100}%` }} className={used > 0.9 ? "warn" : ""} />
            </div>
            <div className="small">
              <strong>{formatBytes(disk.available)}</strong> free of {formatBytes(disk.total)}
            </div>
          </div>
        )}
      </nav>
      <main>
        {/* Tabs stay mounted so scan results survive switching tabs. */}
        <div hidden={tab !== "junk"}>
          <Junk onCleaned={refreshDisk} />
        </div>
        {disk && (
          <>
            <div hidden={tab !== "large"}>
              <Large defaultRoots={disk.default_roots} onCleaned={refreshDisk} />
            </div>
            <div hidden={tab !== "dupes"}>
              <Duplicates defaultRoots={disk.default_dupe_roots} onCleaned={refreshDisk} />
            </div>
          </>
        )}
        {tab === "startup" && <Startup />}
      </main>
    </div>
  );
}
