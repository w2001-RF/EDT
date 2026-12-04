import { observer } from "mobx-react-lite";
import { useEffect } from "react";
import type { AssistantViewModel } from "@edt/viewmodels";
import { AssistantPanel } from "../components/AssistantPanel";
import { useT } from "../i18n";

/** The school's constraints: list, "what if without it", delete; new ones through the assistant. */
export const ConstraintsPage = observer(function ConstraintsPage({ vm }: { vm: AssistantViewModel }) {
  const t = useT();
  const c = t.constraints;
  useEffect(() => {
    void vm.load();
  }, [vm]);

  return (
    <>
      <header className="page-header">
        <div>
          <div className="kicker">{c.kicker}</div>
          <h1>{c.title}</h1>
        </div>
      </header>
      <div className="split wide-side">
        <section className="card panel" aria-label={c.listAria}>
          {vm.rows.length === 0 && vm.busy !== "load" ? (
            <p className="muted">{c.empty}</p>
          ) : (
            <table className="table">
              <thead>
                <tr>
                  <th>{c.colConstraint}</th>
                  <th>{c.colOrigin}</th>
                  <th>
                    <span className="visually-hidden">{c.colActions}</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {vm.rows.map((r) => (
                  <tr key={r.id}>
                    <td>
                      {r.text}
                      {r.source && r.source !== r.text && <div className="muted small">{t.common.quote(r.source)}</div>}
                    </td>
                    <td>
                      <span className={`pill ${r.fromAi ? "info" : "ok"}`}>{r.fromAi ? c.fromAi : c.manual}</span>
                    </td>
                    <td className="row-actions">
                      <button className="btn soft small" onClick={() => void vm.tryWithout(r.id)} disabled={vm.busy !== null}>
                        {c.whatIfWithout}
                      </button>
                      <button
                        className="btn ghost small"
                        onClick={() => {
                          if (window.confirm(c.confirmDelete(r.text))) void vm.remove(r.id);
                        }}
                        disabled={vm.busy !== null}
                      >
                        {c.delete}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          <p className="muted small">{c.note}</p>
        </section>
        <aside className="side">
          <AssistantPanel vm={vm} />
        </aside>
      </div>
    </>
  );
});
