import type { DiffLine } from "@edt/viewmodels";

/** Removed lines in red, added lines in green. */
export function DiffList({ lines }: { lines: DiffLine[] }) {
  if (lines.length === 0) return <p className="muted small">Aucune différence.</p>;
  return (
    <ul className="diff" aria-label="Différences">
      {lines.map((l) => (
        <li key={l.key} className={l.kind}>
          <span aria-hidden="true">{l.kind === "removed" ? "−" : "+"}</span>
          <span className="visually-hidden">{l.kind === "removed" ? "Retiré : " : "Ajouté : "}</span>
          {l.text}
        </li>
      ))}
    </ul>
  );
}
