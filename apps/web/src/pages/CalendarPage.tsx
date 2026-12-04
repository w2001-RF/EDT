import { observer } from "mobx-react-lite";
import { useEffect, useState, type FormEvent } from "react";
import { DAY_KINDS } from "@edt/core";
import type { CalendarViewModel } from "@edt/viewmodels";
import { Banner } from "../components/Banner";
import { useT } from "../i18n";

export const CalendarPage = observer(function CalendarPage({ vm }: { vm: CalendarViewModel }) {
  const c = useT().calendar;
  const [adding, setAdding] = useState(false);
  useEffect(() => {
    if (!vm.calendar && !vm.loading) void vm.load();
  }, [vm]);

  return (
    <>
      <header className="page-header">
        <div>
          <div className="kicker">{c.kicker}</div>
          <h1>{c.title}</h1>
        </div>
        <div className="actions">
          <span className="muted">{c.teachingDays(vm.teachingDays)}</span>
          <button className="btn secondary" onClick={() => setAdding(!adding)} aria-expanded={adding}>
            {c.addDay}
          </button>
        </div>
      </header>
      {vm.error && <Banner kind="error" text={vm.error} onClose={() => (vm.error = null)} />}
      {vm.notice && <Banner kind="notice" text={vm.notice} onClose={() => (vm.notice = null)} />}
      {adding && <ExceptionalDayForm vm={vm} onDone={() => setAdding(false)} />}

      <ul className="legend" aria-label={c.legend}>
        {vm.legend.map((l) => (
          <li key={l.kind}>
            <span className={`swatch${l.dashed ? " dashed" : ""}`} style={{ background: l.background }} />
            {l.label}
          </li>
        ))}
      </ul>

      <section className="card timeline-card" aria-label={c.yearAria}>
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
          <h2 className="plain">{c.volume}</h2>
          <div className="chips" role="group" aria-label={c.classAria}>
            {vm.instance?.classes.map((k) => (
              <button key={k.id} className="chip" aria-pressed={k.id === vm.classId} onClick={() => vm.selectClass(k.id)}>
                {k.code}
              </button>
            ))}
          </div>
          {vm.volumes.length === 0 ? (
            <p className="muted">{c.noVolumes}</p>
          ) : (
            <table className="table">
              <thead>
                <tr>
                  <th>{c.colSubject}</th>
                  <th>{c.colTarget}</th>
                  <th>{c.colPlanned}</th>
                  <th>{c.colGap}</th>
                  <th>{c.colCause}</th>
                </tr>
              </thead>
              <tbody>
                {vm.volumes.map((v) => (
                  <tr key={v.subject}>
                    <td>{v.subject}</td>
                    <td className="num">{v.target}</td>
                    <td className="num">{v.planned}</td>
                    <td className={`num ${v.short ? "bad" : "ok"}`}>{v.gap}</td>
                    <td className="small">{v.causes || "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          <p className="muted small">
            {c.targetNote}
            {vm.periodVersions > 0 && c.periodsCounted(vm.periodVersions)}
          </p>
        </section>

        <section className="card panel">
          <h2 className="brand-h">{c.rentree}</h2>
          <ul className="staggered">
            {c.staggered.map(([date, who, start]) => (
              <li key={date}>
                <span className={`date-tag${start ? " navy" : ""}`}>{date}</span>
                {who}
              </li>
            ))}
          </ul>
          <h2 className="brand-h">{c.toConfirm}</h2>
          <p className="small">{c.lunarNote}</p>
          <ul className="provisional">
            {vm.provisional.map((p) => (
              <ConfirmHoliday key={p.label} vm={vm} label={p.label} dates={p.dates} />
            ))}
          </ul>
          {vm.provisional.length === 0 && <p className="muted small">{c.allConfirmed}</p>}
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
  const t = useT();
  const c = t.calendar;
  const [shift, setShift] = useState(0);
  return (
    <li>
      <span>
        {label}{" "}
        <bdi className="muted" dir="ltr">
          ~{dates}
        </bdi>
      </span>
      <span className="confirm">
        <select value={shift} onChange={(e) => setShift(Number(e.target.value))} aria-label={c.shiftAria(label)}>
          <option value={-1}>{c.dayBefore}</option>
          <option value={0}>{c.onDate}</option>
          <option value={1}>{c.dayAfter}</option>
        </select>
        <button className="btn small secondary" onClick={() => void vm.confirmHoliday(label, shift)} disabled={vm.busy}>
          {t.common.confirm}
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
  const t = useT();
  const c = t.calendar;
  const [date, setDate] = useState("");
  const [label, setLabel] = useState("");
  async function submit(e: FormEvent) {
    e.preventDefault();
    if (await vm.addExceptionalDay(date, label.trim())) onDone();
  }
  return (
    <form className="card panel declare-form" onSubmit={submit} aria-label={c.addDay}>
      <label>
        {c.date}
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
        {c.label}
        <input value={label} onChange={(e) => setLabel(e.target.value)} placeholder={c.labelPlaceholder} required />
      </label>
      <div className="row-actions">
        <button className="btn primary" disabled={vm.busy}>
          {c.add}
        </button>
        <button type="button" className="btn ghost" onClick={onDone}>
          {t.common.cancel}
        </button>
      </div>
    </form>
  );
});
