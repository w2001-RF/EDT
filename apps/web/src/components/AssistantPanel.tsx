import { observer } from "mobx-react-lite";
import type { Conflict } from "@edt/api-client";
import type { AssistantViewModel } from "@edt/viewmodels";
import { Banner } from "./Banner";
import { useT } from "../i18n";

/** "Assistant IA" panel: conflict explanation, sentence -> constraint, Confirmer / Rejeter. */
export const AssistantPanel = observer(function AssistantPanel({
  vm,
  conflict,
}: {
  vm: AssistantViewModel;
  conflict?: Conflict | null;
}) {
  const t = useT();
  const a = t.assistant;
  const p = vm.proposal;
  return (
    <section className="card panel assistant" aria-label={a.title}>
      <h2>{a.title}</h2>
      {vm.error && <Banner kind="error" text={vm.error} onClose={vm.dismiss} />}
      {vm.notice && <Banner kind="notice" text={vm.notice} onClose={vm.dismiss} />}

      {conflict && (
        <div className="assistant-block">
          <p className="small">
            <strong>{a.noTimetable}</strong>
            {a.conflictLessons(conflict.lessons.length)}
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
              {vm.busy === "explain" ? t.common.analysing : a.explain}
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
        <label htmlFor="assistant-text">{a.label}</label>
        <textarea
          id="assistant-text"
          rows={2}
          value={vm.text}
          placeholder={a.placeholder}
          onChange={(e) => vm.setText(e.target.value)}
        />
        <button className="btn secondary small" disabled={vm.busy !== null}>
          {vm.busy === "propose" ? a.translating : a.propose}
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
              {t.common.confirm}
            </button>
            {p.constraint && (
              <button className="btn soft small" onClick={() => void vm.tryProposal()} disabled={vm.busy !== null}>
                {vm.busy === "whatif" ? t.common.solving : a.tryFirst}
              </button>
            )}
            <button className="btn ghost small" onClick={vm.reject} disabled={vm.busy !== null}>
              {a.reject}
            </button>
          </div>
        </div>
      )}

      <Scenario vm={vm} />
      <p className="muted small">{a.footer}</p>
    </section>
  );
});

export const Scenario = observer(function Scenario({ vm }: { vm: AssistantViewModel }) {
  const t = useT();
  const s = vm.scenario;
  if (!s) return null;
  return (
    <div className="assistant-block scenario" aria-live="polite">
      <p className="small">
        <strong>{s.title}</strong> <span className={`pill ${s.feasible ? "ok" : "danger"}`}>{s.feasible ? t.assistant.feasible : t.assistant.infeasible}</span>
      </p>
      <p>{s.summary}</p>
      {s.summary !== s.figures && <p className="muted small">{s.figures}</p>}
      <button className="btn ghost small" onClick={vm.clearScenario}>
        {t.common.close}
      </button>
    </div>
  );
});
