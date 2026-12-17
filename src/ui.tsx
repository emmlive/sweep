import { useEffect, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { formatBytes, trashName, type CleanResult, type Progress } from "./api";

/** Live scan progress from the backend's "scan-progress" events. */
export function ScanProgress() {
  const [p, setP] = useState<Progress | null>(null);
  useEffect(() => {
    const un = listen<Progress>("scan-progress", (e) => setP(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, []);
  return (
    <div className="progress">
      <div className="spinner" />
      <div>
        <div className="progress-phase">{p ? `${p.phase}… ${p.count.toLocaleString()}` : "Starting…"}</div>
        {p && <div className="progress-detail">{p.detail}</div>}
      </div>
    </div>
  );
}

export function Empty({ children }: { children: ReactNode }) {
  return <div className="empty">{children}</div>;
}

export function ConfirmModal(props: { title: string; body: ReactNode; confirmLabel: string; onConfirm: () => void; onCancel: () => void }) {
  return (
    <div className="modal-backdrop" onClick={props.onCancel}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <h3>{props.title}</h3>
        <div className="modal-body">{props.body}</div>
        <div className="modal-actions">
          <button className="btn" onClick={props.onCancel}>
            Cancel
          </button>
          <button className="btn primary" onClick={props.onConfirm} autoFocus>
            {props.confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}

export function ResultBanner({ result, onClose }: { result: CleanResult; onClose: () => void }) {
  const [showFailed, setShowFailed] = useState(false);
  return (
    <div className="banner">
      <div className="banner-row">
        <span>
          ✓ Moved {result.trashed.toLocaleString()} item{result.trashed === 1 ? "" : "s"} ({formatBytes(result.freed)}) to the {trashName()}. Empty the {trashName()} to get the
          space back.
        </span>
        <button className="link" onClick={onClose}>
          Dismiss
        </button>
      </div>
      {result.failed.length > 0 && (
        <div className="banner-failed">
          <button className="link" onClick={() => setShowFailed(!showFailed)}>
            {showFailed ? "Hide" : "Show"} {result.failed.length} skipped
          </button>
          {showFailed && (
            <ul>
              {result.failed.map((f) => (
                <li key={f}>{f}</li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}

/** Chips for the folders a scan will cover, with add/remove. */
export function FolderPicker({ folders, onChange }: { folders: string[]; onChange: (f: string[]) => void }) {
  const add = async () => {
    const picked = await open({ directory: true, multiple: true });
    if (!picked) return;
    const list = Array.isArray(picked) ? picked : [picked];
    onChange([...new Set([...folders, ...list])]);
  };
  return (
    <div className="chips">
      {folders.map((f) => (
        <span className="chip" key={f} title={f}>
          {f}
          <button onClick={() => onChange(folders.filter((x) => x !== f))} aria-label={`Remove ${f}`}>
            ×
          </button>
        </span>
      ))}
      <button className="chip add" onClick={add}>
        + Add folder
      </button>
    </div>
  );
}

export function ActionBar(props: { count: number; bytes: number; busy: boolean; onClick: () => void; noun?: string; plural?: string }) {
  return (
    <div className="action-bar">
      <span>
        {props.count > 0 ? (
          <>
            <strong>{formatBytes(props.bytes)}</strong> selected · {props.count.toLocaleString()}{" "}
            {props.count === 1 ? (props.noun ?? "item") : (props.plural ?? `${props.noun ?? "item"}s`)}
          </>
        ) : (
          "Nothing selected"
        )}
      </span>
      <button className="btn primary" disabled={props.count === 0 || props.busy} onClick={props.onClick}>
        Move to {trashName()}
      </button>
    </div>
  );
}
