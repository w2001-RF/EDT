import { observer } from "mobx-react-lite";
import { useEffect } from "react";
import type { AssistantViewModel } from "@edt/viewmodels";
import { AssistantPanel } from "../components/AssistantPanel";

/** The school's constraints: list, "what if without it", delete; new ones through the assistant. */
export const ConstraintsPage = observer(function ConstraintsPage({ vm }: { vm: AssistantViewModel }) {
  useEffect(() => {
    void vm.load();
  }, [vm]);

  return (
    <>
      <header className="page-header">
        <div>
          <div className="kicker">Règles de l'école</div>
          <h1>Contraintes</h1>
        </div>
      </header>
      <div className="split wide-side">
        <section className="card panel" aria-label="Contraintes enregistrées">
          {vm.rows.length === 0 && vm.busy !== "load" ? (
            <p className="muted">Aucune contrainte. Écrivez-en une dans l'assistant, ou importez le classeur de l'école.</p>
          ) : (
            <table className="table">
              <thead>
                <tr>
                  <th>Contrainte</th>
                  <th>Origine</th>
                  <th>
                    <span className="visually-hidden">Actions</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {vm.rows.map((r) => (
                  <tr key={r.id}>
                    <td>
                      {r.text}
                      {r.source && r.source !== r.text && <div className="muted small">« {r.source} »</div>}
                    </td>
                    <td>
                      <span className={`pill ${r.fromAi ? "info" : "ok"}`}>{r.fromAi ? "Assistant" : "Saisie"}</span>
                    </td>
                    <td className="row-actions">
                      <button className="btn soft small" onClick={() => void vm.tryWithout(r.id)} disabled={vm.busy !== null}>
                        Et sans ?
                      </button>
                      <button
                        className="btn ghost small"
                        onClick={() => {
                          if (window.confirm(`Supprimer « ${r.text} » ?`)) void vm.remove(r.id);
                        }}
                        disabled={vm.busy !== null}
                      >
                        Supprimer
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          <p className="muted small">
            « Et sans ? » résout la semaine sans la contrainte, avec le moins de changements possible, sans rien
            enregistrer.
          </p>
        </section>
        <aside className="side">
          <AssistantPanel vm={vm} />
        </aside>
      </div>
    </>
  );
});
