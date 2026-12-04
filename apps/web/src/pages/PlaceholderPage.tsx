import { useT } from "../i18n";

export function PlaceholderPage({ title }: { title: string }) {
  const t = useT();
  return (
    <>
      <header className="page-header">
        <h1>{title}</h1>
      </header>
      <section className="card panel">
        <p>{t.placeholder.unavailable}</p>
        <p className="muted">{t.placeholder.planned}</p>
      </section>
    </>
  );
}
