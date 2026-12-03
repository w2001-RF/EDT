import { observer } from "mobx-react-lite";
import { useEffect } from "react";
import type { VersionsViewModel } from "@edt/viewmodels";
import { Banner } from "../components/Banner";
import { DiffList } from "../components/DiffList";

export const VersionsPage = observer(function VersionsPage({ vm }: { vm: VersionsViewModel }) {
  useEffect(() => {
    void vm.load();
  }, [vm]);

  return (
    <>
      <header className="page-header">
        <div>
          <div className="kicker">Chaque résolution produit une version datée, validée par un humain</div>
          <h1>Versions</h1>
        </div>
      </header>
      {vm.error && <Banner kind="error" text={vm.error} onClose={() => (vm.error = null)} />}
      <div className="split wide-side">
        <section className="card panel">
          {vm.rows.length === 0 && !vm.loading ? (
            <p className="muted">Aucune version : générez une semaine type.</p>
          ) : (
            <table className="table versions">
              <thead>
                <tr>
                  <th>Version</th>
                  <th>Portée</th>
                  <th>Origine</th>
                  <th>Créée</th>
                  <th>Statut</th>
                </tr>
              </thead>
              <tbody>
                {vm.rows.map((r) => (
                  <tr key={r.id} className={r.selected ? "selected" : ""}>
                    <td>
                      <button className="link" onClick={() => void vm.select(r.id)} aria-pressed={r.selected}>
                        {r.label}
                      </button>
                    </td>
                    <td>{r.scope}</td>
                    <td className="muted">{r.origin}</td>
                    <td className="muted">{r.created}</td>
                    <td>
                      <span className={`pill ${r.validated ? "ok" : "info"}`}>{r.status}</span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </section>
        <section className="card panel" aria-live="polite">
          <h2 className="plain">
            {vm.diff ? `${vm.diff.from.label} → ${vm.diff.to.label}` : "Différences"}
          </h2>
          {vm.diffNote && <p className="muted">{vm.diffNote}</p>}
          {vm.diff && (
            <>
              <p className="small">{vm.summary}</p>
              <DiffList lines={vm.lines} />
            </>
          )}
        </section>
      </div>
    </>
  );
});
