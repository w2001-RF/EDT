import { observer } from "mobx-react-lite";
import { useEffect, useState, type FormEvent } from "react";
import type { AbsencesViewModel } from "@edt/viewmodels";
import { Banner } from "../components/Banner";
import { DiffList } from "../components/DiffList";
import { useT } from "../i18n";

export const AbsencesPage = observer(function AbsencesPage({ vm }: { vm: AbsencesViewModel }) {
  const a = useT().absences;
  const [declaring, setDeclaring] = useState(false);

  useEffect(() => {
    if (!vm.instance && !vm.loading) void vm.load();
  }, [vm]);

  return (
    <>
      <header className="page-header">
        <div>
          <div className="kicker">{a.kicker}</div>
          <h1>{a.title}</h1>
        </div>
        <div className="actions">
          <button className="btn primary" onClick={() => setDeclaring(!declaring)} aria-expanded={declaring}>
            {a.declare}
          </button>
        </div>
      </header>
      {vm.error && <Banner kind="error" text={vm.error} onClose={() => (vm.error = null)} />}
      {vm.notice && <Banner kind="notice" text={vm.notice} onClose={() => (vm.notice = null)} />}
      {declaring && <DeclareForm vm={vm} onDone={() => setDeclaring(false)} />}

      <div className="absences-layout">
        <section aria-label={a.listAria}>
          <ul className="absence-list">
            {vm.cards.map((c) => (
              <li key={c.id}>
                <button
                  className={`card absence-card${c.selected ? " selected" : ""}`}
                  aria-pressed={c.selected}
                  onClick={() => void vm.select(c.id)}
                >
                  <span className="absence-top">
                    <strong>{c.teacher}</strong>
                    <span className={`pill ${c.status.tone}`}>{c.status.label}</span>
                  </span>
                  <span className="small">{c.detail}</span>
                  <span className="muted small">{c.dates}</span>
                  <span className="muted small">{c.progress}</span>
                </button>
              </li>
            ))}
          </ul>
          {vm.cards.length === 0 && !vm.loading && <p className="muted">{a.none}</p>}
          <p className="muted small privacy">{a.privacy}</p>
        </section>

        <section className="card panel" aria-live="polite">
          {!vm.summary ? (
            <p className="muted">{a.select}</p>
          ) : vm.isLong ? (
            <LongAbsence vm={vm} />
          ) : (
            <ShortAbsence vm={vm} />
          )}
        </section>
      </div>
    </>
  );
});

const ShortAbsence = observer(function ShortAbsence({ vm }: { vm: AbsencesViewModel }) {
  const t = useT();
  const a = t.absences;
  const s = vm.summary!;
  return (
    <>
      <div className="panel-head">
        <div>
          <h2 className="plain">
            {a.toCover(s.teacher_name, s.sessions)}
          </h2>
          <p className="muted small">{a.ranked}</p>
        </div>
        {vm.uncovered > 0 && (
          <button className="btn secondary" onClick={vm.autoCover} disabled={vm.busy !== null}>
            {vm.busy === "auto" ? a.assigning : a.assignAll(vm.uncovered)}
          </button>
        )}
      </div>
      {s.suggest_period && (
        <p className="small">
          {a.longAbsence}{" "}
          <button className="link" onClick={() => vm.setCoverBySession(false)}>
            {a.createPeriodInstead}
          </button>
        </p>
      )}
      {vm.sessionRows.length === 0 && (
        <p className="muted">{a.noSessions}</p>
      )}
      <ol className="sessions-to-cover">
        {vm.sessionRows.map((row) => (
          <li key={row.key} className="cover-row">
            <div className="cover-session">
              <span className="date-tag">{row.when}</span>
              <span>{row.what}</span>
              {row.cover ? (
                <span className={`pill ${row.pending ? "info" : "ok"}`}>
                  {row.pending ? `${row.cover} · ${a.pending}` : row.cover}
                </span>
              ) : (
                <span className="pill danger">{a.toCoverPill}</span>
              )}
            </div>
            <ul className="cover-options">
              {row.options.map((o) => (
                <li key={o.key} className={o.assigned ? "assigned" : ""}>
                  <div>
                    <strong>{o.label}</strong>
                    <div className="muted small">{o.detail}</div>
                  </div>
                  <button
                    className={`btn small ${o.assigned ? "soft" : "secondary"}`}
                    onClick={() => void vm.assign(row.session, o.option.cover)}
                    disabled={o.assigned || vm.busy !== null}
                  >
                    {o.assigned ? a.assigned : a.assign}
                  </button>
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ol>
      <section className="assistant-block" aria-label={a.adviceTitle}>
        <div className="panel-head">
          <h3>{a.adviceTitle}</h3>
          <button className="btn soft small" onClick={() => void vm.askAdvice()} disabled={vm.busy !== null}>
            {vm.busy === "advice" ? t.common.analysing : vm.advice ? a.refresh : a.ask}
          </button>
        </div>
        {vm.advice ? (
          <>
            <p>{vm.advice.summary}</p>
            {vm.notifications.length > 0 && (
              <>
                <h4 className="small">{a.drafts}</h4>
                <ul className="notifications">
                  {vm.notifications.map((n, i) => (
                    <li key={i}>
                      <strong>{n.teacher}</strong>
                      <p>{n.message}</p>
                      <button className="btn ghost small" onClick={() => void navigator.clipboard?.writeText(n.message)}>
                        {a.copy}
                      </button>
                    </li>
                  ))}
                </ul>
              </>
            )}
          </>
        ) : (
          <p className="muted small">{a.adviceNote}</p>
        )}
      </section>
    </>
  );
});

const LongAbsence = observer(function LongAbsence({ vm }: { vm: AbsencesViewModel }) {
  const t = useT();
  const a = t.absences;
  const s = vm.summary!;
  const plan = vm.detail?.period;
  if (!plan) {
    return (
      <>
        <h2 className="plain">{a.longTitle(s.teacher_name)}</h2>
        <p>{a.longExplain(s.sessions)}</p>
        <form
          className="inline-form"
          onSubmit={(e) => {
            e.preventDefault();
            void vm.planPeriod();
          }}
        >
          <label>
            {a.substitute}
            <input value={vm.substituteName} onChange={(e) => vm.setSubstituteName(e.target.value)} required />
          </label>
          <button className="btn primary" disabled={vm.busy !== null}>
            {vm.busy === "period" ? t.common.solving : a.createPeriod}
          </button>
        </form>
        <p className="small">
          <button className="link" onClick={() => vm.setCoverBySession(true)}>
            {a.coverBySession}
          </button>
        </p>
      </>
    );
  }
  const validated = vm.periodValidated;
  return (
    <>
      <div className="panel-head">
        <div>
          <h2 className="plain">
            {a.periodTitle(plan.version.label, vm.teacherName(plan.substitute), s.teacher_name)}
          </h2>
          <p className="muted small">{a.from(vm.periodDates)}</p>
        </div>
        <span className={`pill ${validated ? "ok" : "info"}`}>{validated ? t.common.validated : t.common.draft}</span>
      </div>
      <div className="kpis three">
        <Kpi label={a.kpiMoved} value={plan.diff.moved} />
        <Kpi label={a.kpiTeacherChanged} value={plan.diff.teacher_changed} />
        <Kpi label={a.kpiUnchanged} value={plan.diff.unchanged} />
      </div>
      {plan.strategy && <p className="small">{a.strategy[plan.strategy]}</p>}
      <h3 className="plain">{a.diffExtract}</h3>
      <DiffList lines={vm.diffPreview} />
      <div className="row-actions">
        {!validated && (
          <button className="btn primary" onClick={vm.validatePeriod} disabled={vm.busy !== null}>
            {t.common.validateVersion(plan.version.label)}
          </button>
        )}
        {vm.allDiffLines.length > vm.diffPreview.length || vm.showFullDiff ? (
          <button className="btn secondary" onClick={vm.toggleFullDiff}>
            {vm.showFullDiff ? a.reduceDiff : a.fullDiff(plan.diff.changes.length)}
          </button>
        ) : null}
      </div>
    </>
  );
});

function Kpi({ label, value }: { label: string; value: number }) {
  return (
    <div className="card kpi">
      <div className="kpi-label">{label}</div>
      <div className="kpi-value">{value}</div>
    </div>
  );
}

const DeclareForm = observer(function DeclareForm({ vm, onDone }: { vm: AbsencesViewModel; onDone: () => void }) {
  const t = useT();
  const a = t.absences;
  const [teacher, setTeacher] = useState<number | "">("");
  const [first, setFirst] = useState("");
  const [last, setLast] = useState("");
  const [reason, setReason] = useState("");

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (teacher === "") return;
    const ok = await vm.declare({ teacher, first, last: last || first, reason: reason.trim() || null });
    if (ok) onDone();
  }

  return (
    <form className="card panel declare-form" onSubmit={submit} aria-label={a.declare}>
      <label>
        {a.teacher}
        <select value={teacher} onChange={(e) => setTeacher(e.target.value ? Number(e.target.value) : "")} required>
          <option value="">{a.choose}</option>
          {vm.instance?.teachers.map((t) => (
            <option key={t.id} value={t.id}>
              {t.name}
            </option>
          ))}
        </select>
      </label>
      <label>
        {a.fromDate}
        <input type="date" value={first} onChange={(e) => setFirst(e.target.value)} required />
      </label>
      <label>
        {a.toDate}
        <input type="date" value={last} min={first} onChange={(e) => setLast(e.target.value)} />
      </label>
      <label className="grow">
        {a.reason}
        <input value={reason} onChange={(e) => setReason(e.target.value)} placeholder={a.reasonPlaceholder} />
      </label>
      <div className="row-actions">
        <button className="btn primary" disabled={vm.busy !== null}>
          {a.submit}
        </button>
        <button type="button" className="btn ghost" onClick={onDone}>
          {t.common.cancel}
        </button>
      </div>
    </form>
  );
});
