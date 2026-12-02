const PHASE: Record<string, string> = {
  absences: "phase 2 (réparation : remplacements, congés longs)",
  versions: "phase 2 (versionnage et diff)",
};

export function PlaceholderPage({ title, route }: { title: string; route: string }) {
  return (
    <>
      <header className="page-header">
        <h1>{title}</h1>
      </header>
      <section className="card panel">
        <p>Cet écran n'est pas encore disponible.</p>
        <p className="muted">Prévu : {PHASE[route] ?? "à concevoir (voir docs/specification-ecrans.md)"}.</p>
      </section>
    </>
  );
}
