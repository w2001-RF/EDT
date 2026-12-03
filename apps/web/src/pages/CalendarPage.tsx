import { observer } from "mobx-react-lite";
import { useEffect, useState, type FormEvent } from "react";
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
  const [adding, setAdding] = useState(false);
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
          <button className="btn secondary" onClick={() => setAdding(!adding)} aria-expanded={adding}>
            Ajouter un jour exceptionnel
          </button>
        </div>
      </header>
      {vm.error && <Banner kind="error" text={vm.error} onClose={() => (vm.error = null)} />}
      {vm.notice && <Banner kind="notice" text={vm.notice} onClose={() => (vm.notice = null)} />}
      {adding && <ExceptionalDayForm vm={vm} onDone={() => setAdding(false)} />}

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
          <h2 className="plain">Volume annuel</h2>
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
                  <th>Cible</th>
                  <th>Planifié</th>
                  <th>Écart</th>
                  <th>Cause</th>
                </tr>
              </thead>
              <tbody>
                {vm.volumes.map((v) => (
                  <tr key={v.subject}>
                    <td>{v.subject}</td>
                    <td>{v.target}</td>
                    <td>{v.planned}</td>
                    <td className={v.short ? "bad" : "ok"}>{v.gap}</td>
                    <td className="small">{v.causes || "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          <p className="muted small">
            Cible : volume de la semaine type sur toutes les semaines de cours, en attendant les grilles horaires
            officielles (AREF).
            {vm.periodVersions > 0 && ` ${vm.periodVersions} période(s) de remplacement prise(s) en compte.`}
          </p>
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
              <ConfirmHoliday key={p.label} vm={vm} label={p.label} dates={p.dates} />
            ))}
          </ul>
          {vm.provisional.length === 0 && <p className="muted small">Toutes les fêtes sont confirmées.</p>}
        </section>
      </div>
    </>
  );
});

const ConfirmHoliday = observer(function ConfirmHoliday({
  vm,
  label,
  dates,
}: {
  vm: CalendarViewModel;
  label: string;
  dates: string;
}) {
  const [shift, setShift] = useState(0);
  return (
    <li>
      <span>
        {label} <span className="muted">~{dates}</span>
      </span>
      <span className="confirm">
        <select value={shift} onChange={(e) => setShift(Number(e.target.value))} aria-label={`Décalage officiel de ${label}`}>
          <option value={-1}>la veille</option>
          <option value={0}>à la date prévue</option>
          <option value={1}>le lendemain</option>
        </select>
        <button className="btn small secondary" onClick={() => void vm.confirmHoliday(label, shift)} disabled={vm.busy}>
          Confirmer
        </button>
      </span>
    </li>
  );
});

const ExceptionalDayForm = observer(function ExceptionalDayForm({
  vm,
  onDone,
}: {
  vm: CalendarViewModel;
  onDone: () => void;
}) {
  const [date, setDate] = useState("");
  const [label, setLabel] = useState("");
  async function submit(e: FormEvent) {
    e.preventDefault();
    if (await vm.addExceptionalDay(date, label.trim())) onDone();
  }
  return (
    <form className="card panel declare-form" onSubmit={submit} aria-label="Ajouter un jour exceptionnel">
      <label>
        Date
        <input
          type="date"
          value={date}
          min={vm.calendar?.first_day}
          max={vm.calendar?.last_day}
          onChange={(e) => setDate(e.target.value)}
          required
        />
      </label>
      <label className="grow">
        Libellé
        <input value={label} onChange={(e) => setLabel(e.target.value)} placeholder="Journée pédagogique" required />
      </label>
      <div className="row-actions">
        <button className="btn primary" disabled={vm.busy}>
          Ajouter
        </button>
        <button type="button" className="btn ghost" onClick={onDone}>
          Annuler
        </button>
      </div>
    </form>
  );
});
