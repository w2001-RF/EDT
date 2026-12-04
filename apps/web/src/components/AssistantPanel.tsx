import { observer } from "mobx-react-lite";
import type { Conflict } from "@edt/api-client";
import type { AssistantViewModel } from "@edt/viewmodels";
import { Banner } from "./Banner";

/** "Assistant IA" panel: conflict explanation, sentence -> constraint, Confirmer / Rejeter. */
export const AssistantPanel = observer(function AssistantPanel({
  vm,
  conflict,
}: {
  vm: AssistantViewModel;
  conflict?: Conflict | null;
}) {
  const p = vm.proposal;
  return (
    <section className="card panel assistant" aria-label="Assistant IA">
      <h2>Assistant IA</h2>
      {vm.error && <Banner kind="error" text={vm.error} onClose={vm.dismiss} />}
      {vm.notice && <Banner kind="notice" text={vm.notice} onClose={vm.dismiss} />}

      {conflict && (
        <div className="assistant-block">
          <p className="small">
            <strong>Aucun emploi du temps possible</strong> : {conflict.lessons.length} séance(s) ne peuvent pas être
            placées ensemble.
          </p>
          {vm.explanation ? (
            <>
              <p>{vm.explanation.text}</p>
              {vm.explanation.suggestions.length > 0 && (
                <ul className="suggestions">
                  {vm.explanation.suggestions.map((s, i) => (
                    <li key={i}>{s}</li>
                  ))}
                </ul>
              )}
            </>
          ) : (
            <button className="btn soft small" onClick={() => void vm.explain(conflict)} disabled={vm.busy !== null}>
              {vm.busy === "explain" ? "Analyse…" : "Expliquer le conflit"}
            </button>
          )}
        </div>
      )}

      <form
        className="assistant-form"
        onSubmit={(e) => {
          e.preventDefault();
          void vm.propose();
        }}
      >
        <label htmlFor="assistant-text">Nouvelle contrainte, en une phrase</label>
        <textarea
          id="assistant-text"
          rows={2}
          value={vm.text}
          placeholder="Mme Benani ne peut pas enseigner le mercredi après-midi"
          onChange={(e) => vm.setText(e.target.value)}
        />
        <button className="btn secondary small" disabled={vm.busy !== null}>
          {vm.busy === "propose" ? "Traduction…" : "Proposer"}
        </button>
      </form>

      {p && (
        <div className="assistant-block proposal" aria-live="polite">
          <p className="small">{p.explanation}</p>
          {p.constraint && (
            <>
              {p.description && <p className="proposal-text">{p.description}</p>}
              <code className="proposal-code">{vm.proposalCode}</code>
            </>
          )}
          {p.problems.length > 0 && (
            <ul className="bad small">
              {p.problems.map((x, i) => (
                <li key={i}>{x}</li>
              ))}
            </ul>
          )}
          <div className="row-actions">
            <button className="btn primary small" onClick={() => void vm.confirm()} disabled={!vm.canConfirm || vm.busy !== null}>
              Confirmer
            </button>
            {p.constraint && (
              <button className="btn soft small" onClick={() => void vm.tryProposal()} disabled={vm.busy !== null}>
                {vm.busy === "whatif" ? "Résolution…" : "Tester d'abord"}
              </button>
            )}
            <button className="btn ghost small" onClick={vm.reject} disabled={vm.busy !== null}>
              Rejeter
            </button>
          </div>
        </div>
      )}

      <Scenario vm={vm} />
      <p className="muted small">L'assistant propose ; rien n'est enregistré sans « Confirmer ».</p>
    </section>
  );
});

export const Scenario = observer(function Scenario({ vm }: { vm: AssistantViewModel }) {
  const s = vm.scenario;
  if (!s) return null;
  return (
    <div className="assistant-block scenario" aria-live="polite">
      <p className="small">
        <strong>{s.title}</strong> <span className={`pill ${s.feasible ? "ok" : "danger"}`}>{s.feasible ? "Faisable" : "Infaisable"}</span>
      </p>
      <p>{s.summary}</p>
      {s.summary !== s.figures && <p className="muted small">{s.figures}</p>}
      <button className="btn ghost small" onClick={vm.clearScenario}>
        Fermer
      </button>
    </div>
  );
});
