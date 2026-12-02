export function Banner({ kind, text, onClose }: { kind: "error" | "notice"; text: string; onClose: () => void }) {
  return (
    <div className={`banner ${kind}`} role={kind === "error" ? "alert" : "status"}>
      <span>{text}</span>
      <button className="btn ghost small" onClick={onClose} aria-label="Fermer le message">
        ✕
      </button>
    </div>
  );
}
