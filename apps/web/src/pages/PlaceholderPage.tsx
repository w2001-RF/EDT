const PHASE: Record<string, string> = {
  constraints: "phase 3 (saisie en langage naturel avec l'assistant IA)",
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
