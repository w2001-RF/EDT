import { observer } from "mobx-react-lite";
import { useEffect } from "react";
import type { VersionsViewModel } from "@edt/viewmodels";
import { Banner } from "../components/Banner";
import { DiffList } from "../components/DiffList";
import { useT } from "../i18n";

export const VersionsPage = observer(function VersionsPage({ vm }: { vm: VersionsViewModel }) {
  const t = useT();
  const v = t.versions;
  useEffect(() => {
    void vm.load();
  }, [vm]);

  return (
    <>
      <header className="page-header">
        <div>
          <div className="kicker">{v.kicker}</div>
          <h1>{v.title}</h1>
        </div>
      </header>
      {vm.error && <Banner kind="error" text={vm.error} onClose={() => (vm.error = null)} />}
      <div className="split wide-side">
        <section className="card panel">
          {vm.rows.length === 0 && !vm.loading ? (
            <p className="muted">{v.none}</p>
          ) : (
            <table className="table versions">
              <thead>
                <tr>
                  <th>{v.colVersion}</th>
                  <th>{v.colScope}</th>
                  <th>{v.colOrigin}</th>
                  <th>{v.colCreated}</th>
                  <th>{v.colStatus}</th>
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
            {vm.diff ? `${vm.diff.from.label} ${t.arrow} ${vm.diff.to.label}` : v.diffTitle}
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
