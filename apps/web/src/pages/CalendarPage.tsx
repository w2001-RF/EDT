import { observer } from "mobx-react-lite";
import { useEffect } from "react";
import { DAY_KINDS } from "@edt/core";
import type { CalendarViewModel } from "@edt/viewmodels";
import { Banner } from "../components/Banner";

const STAGGERED: [string, string, boolean][] = [
  ["JEU 27 AOÛT", "Personnel administratif et éducatif", false],
  ["JEU 3 SEPT.", "Maternelle et primaire", false],
  ["VEN 4 SEPT.", "Collège (1re, 2e et 3e année)", false],
  ["LUN 7 SEPT.", "Début des cours, cérémonie d'ouverture", true],
];

export const CalendarPage = observer(function CalendarPage({ vm }: { vm: CalendarViewModel }) {
  useEffect(() => {
    if (!vm.calendar && !vm.loading) void vm.load();
  }, [vm]);

  return (
    <>
      <header className="page-header">
        <div>
          <div className="kicker">Sources : décision ministérielle 047.26 + calendrier interne École Plus</div>
          <h1>Calendrier annuel 2026-2027</h1>
        </div>
        <div className="actions">
          <span className="muted">{vm.teachingDays} jours de cours</span>
        </div>
      </header>
      {vm.error && <Banner kind="error" text={vm.error} onClose={() => (vm.error = null)} />}

      <ul className="legend" aria-label="Légende">
        {vm.legend.map((l) => (
          <li key={l.kind}>
            <span className={`swatch${l.dashed ? " dashed" : ""}`} style={{ background: l.background }} />
            {l.label}
          </li>
        ))}
      </ul>

      <section className="card timeline-card" aria-label="Année scolaire">
        <div className="timeline">
          <div className="tl-row tl-head">
            <div />
            {Array.from({ length: 31 }, (_, i) => (
              <div key={i}>{i + 1}</div>
            ))}
          </div>
          {vm.months.map((m) => (
            <div className="tl-row" key={m.label}>
              <div className="tl-month">{m.label}</div>
              {m.days.map((d) => {
                const k = DAY_KINDS[d.kind];
                return (
                  <div
                    key={d.date}
                    className={`tl-day${k.dashed ? " dashed" : ""}`}
                    style={{ background: k.background, gridColumn: d.day + 1 }}
                    title={d.tip}
                    aria-label={d.tip}
                    role="img"
                  />
                );
              })}
            </div>
          ))}
        </div>
      </section>

      <div className="split">
        <section className="card panel wide">
          <h2 className="plain">Volume annuel planifié</h2>
          <div className="chips" role="group" aria-label="Classe">
            {vm.instance?.classes.map((c) => (
              <button key={c.id} className="chip" aria-pressed={c.id === vm.classId} onClick={() => vm.selectClass(c.id)}>
                {c.code}
              </button>
            ))}
          </div>
          {vm.volumes.length === 0 ? (
            <p className="muted">Générez une semaine type pour calculer les volumes annuels.</p>
          ) : (
            <table className="table">
              <thead>
                <tr>
                  <th>Matière</th>
                  <th>Planifié</th>
                </tr>
              </thead>
              <tbody>
                {vm.volumes.map((v) => (
                  <tr key={v.subject}>
                    <td>{v.subject}</td>
                    <td>{v.planned}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          <p className="muted small">Cibles officielles et écarts : phase 2 (grilles horaires AREF).</p>
        </section>

        <section className="card panel">
          <h2 className="brand-h">Rentrée École Plus</h2>
          <ul className="staggered">
            {STAGGERED.map(([date, who, start]) => (
              <li key={date}>
                <span className={`date-tag${start ? " navy" : ""}`}>{date}</span>
                {who}
              </li>
            ))}
          </ul>
          <h2 className="brand-h">Fêtes à confirmer</h2>
          <p className="small">Dates lunaires stockées à ±1 jour. À la confirmation, la semaine concernée est replanifiée.</p>
          <ul className="provisional">
            {vm.provisional.map((p) => (
              <li key={p.label}>
                <span>{p.label}</span>
                <span className="muted">~{p.dates}</span>
              </li>
            ))}
          </ul>
        </section>
      </div>
    </>
  );
});
