import { useT } from "../i18n";

export function Banner({ kind, text, onClose }: { kind: "error" | "notice"; text: string; onClose: () => void }) {
  const t = useT();
  return (
    <div className={`banner ${kind}`} role={kind === "error" ? "alert" : "status"}>
      <span>{text}</span>
      <button className="btn ghost small" onClick={onClose} aria-label={t.common.closeMessage}>
        ✕
      </button>
    </div>
  );
}
