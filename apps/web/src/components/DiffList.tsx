import type { DiffLine } from "@edt/viewmodels";
import { useT } from "../i18n";

/** Removed lines in red, added lines in green. */
export function DiffList({ lines }: { lines: DiffLine[] }) {
  const t = useT();
  if (lines.length === 0) return <p className="muted small">{t.diff.none}</p>;
  return (
    <ul className="diff" aria-label={t.diff.aria}>
      {lines.map((l) => (
        <li key={l.key} className={l.kind}>
          <span aria-hidden="true">{l.kind === "removed" ? "−" : "+"}</span>
          <span className="visually-hidden">{l.kind === "removed" ? t.diff.removed : t.diff.added}</span>
          {l.text}
        </li>
      ))}
    </ul>
  );
}
