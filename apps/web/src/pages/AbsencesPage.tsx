import { observer } from "mobx-react-lite";
import { useEffect, useState, type FormEvent } from "react";
import type { AbsencesViewModel } from "@edt/viewmodels";
import { Banner } from "../components/Banner";
import { DiffList } from "../components/DiffList";

export const AbsencesPage = observer(function AbsencesPage({ vm }: { vm: AbsencesViewModel }) {
  const [declaring, setDeclaring] = useState(false);

  useEffect(() => {
    if (!vm.instance && !vm.loading) void vm.load();
  }, [vm]);

  return (
    <>
      <header className="page-header">
        <div>
          <div className="kicker">Réparation du planning</div>
          <h1>Absences et remplacements</h1>
        </div>
        <div className="actions">
          <button className="btn primary" onClick={() => setDeclaring(!declaring)} aria-expanded={declaring}>
            Déclarer une absence
          </button>
        </div>
      </header>
      {vm.error && <Banner kind="error" text={vm.error} onClose={() => (vm.error = null)} />}
      {vm.notice && <Banner kind="notice" text={vm.notice} onClose={() => (vm.notice = null)} />}
      {declaring && <DeclareForm vm={vm} onDone={() => setDeclaring(false)} />}

      <div className="absences-layout">
        <section aria-label="Absences">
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
          {vm.cards.length === 0 && !vm.loading && <p className="muted">Aucune absence déclarée.</p>}
          <p className="muted small privacy">
            Le motif reste dans l'école : il n'est jamais transmis à l'assistant IA (une absence n'est qu'une
            indisponibilité anonyme).
          </p>
        </section>

        <section className="card panel" aria-live="polite">
          {!vm.summary ? (
            <p className="muted">Sélectionnez une absence.</p>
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
  const s = vm.summary!;
  return (
    <>
      <div className="panel-head">
        <div>
          <h2 className="plain">
            {s.teacher_name} · {s.sessions} séance{s.sessions > 1 ? "s" : ""} à couvrir
          </h2>
          <p className="muted small">
            Options classées : enseignant qualifié et libre, la charge la plus basse d'abord ; sinon étude surveillée.
          </p>
        </div>
        {vm.uncovered > 0 && (
          <button className="btn secondary" onClick={vm.autoCover} disabled={vm.busy !== null}>
            {vm.busy === "auto" ? "Affectation…" : `Tout affecter (${vm.uncovered})`}
          </button>
        )}
      </div>
      {s.suggest_period && (
        <p className="small">
          Absence longue.{" "}
          <button className="link" onClick={() => vm.setCoverBySession(false)}>
            Créer plutôt une période avec un vacataire
          </button>
        </p>
      )}
      {vm.sessionRows.length === 0 && (
        <p className="muted">Aucune séance de cet enseignant pendant les jours de cours de l'absence.</p>
      )}
      <ol className="sessions-to-cover">
        {vm.sessionRows.map((row) => (
          <li key={row.key} className="cover-row">
            <div className="cover-session">
              <span className="date-tag">{row.when}</span>
              <span>{row.what}</span>
              {row.cover ? <span className="pill ok">{row.cover}</span> : <span className="pill danger">À couvrir</span>}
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
                    {o.assigned ? "Affecté" : "Affecter"}
                  </button>
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ol>
      <section className="assistant-block" aria-label="Recommandation de l'assistant IA">
        <div className="panel-head">
          <h3>Recommandation de l'assistant IA</h3>
          <button className="btn soft small" onClick={() => void vm.askAdvice()} disabled={vm.busy !== null}>
            {vm.busy === "advice" ? "Analyse…" : vm.advice ? "Actualiser" : "Demander"}
          </button>
        </div>
        {vm.advice ? (
          <>
            <p>{vm.advice.summary}</p>
            {vm.notifications.length > 0 && (
              <>
                <h4 className="small">Messages à envoyer (brouillons)</h4>
                <ul className="notifications">
                  {vm.notifications.map((n, i) => (
                    <li key={i}>
                      <strong>{n.teacher}</strong>
                      <p>{n.message}</p>
                      <button className="btn ghost small" onClick={() => void navigator.clipboard?.writeText(n.message)}>
                        Copier
                      </button>
                    </li>
                  ))}
                </ul>
              </>
            )}
          </>
        ) : (
          <p className="muted small">L'assistant ne reçoit ni le motif de l'absence ni aucune donnée personnelle des élèves.</p>
        )}
      </section>
    </>
  );
});

const LongAbsence = observer(function LongAbsence({ vm }: { vm: AbsencesViewModel }) {
  const s = vm.summary!;
  const plan = vm.detail?.period;
  if (!plan) {
    return (
      <>
        <h2 className="plain">{s.teacher_name} · absence longue</h2>
        <p>
          Une nouvelle période est créée pour ces dates : un vacataire reprend les {s.sessions} séances, puis le moteur
          re-résout la semaine en épinglant tout le reste. Vous relisez le diff avant de valider.
        </p>
        <form
          className="inline-form"
          onSubmit={(e) => {
            e.preventDefault();
            void vm.planPeriod();
          }}
        >
          <label>
            Vacataire
            <input value={vm.substituteName} onChange={(e) => vm.setSubstituteName(e.target.value)} required />
          </label>
          <button className="btn primary" disabled={vm.busy !== null}>
            {vm.busy === "period" ? "Résolution…" : "Créer la période et re-résoudre"}
          </button>
        </form>
        <p className="small">
          <button className="link" onClick={() => vm.setCoverBySession(true)}>
            Couvrir plutôt séance par séance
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
            Période {plan.version.label} · {vm.teacherName(plan.substitute)} remplace {s.teacher_name}
          </h2>
          <p className="muted small">Du {vm.periodDates}</p>
        </div>
        <span className={`pill ${validated ? "ok" : "info"}`}>{validated ? "Validée" : "Brouillon"}</span>
      </div>
      <div className="kpis three">
        <Kpi label="Séances déplacées" value={plan.diff.moved} />
        <Kpi label="Enseignant changé" value={plan.diff.teacher_changed} />
        <Kpi label="Séances inchangées" value={plan.diff.unchanged} />
      </div>
      {plan.strategy && <p className="small">{STRATEGY[plan.strategy]}</p>}
      <h3 className="plain">Extrait du diff</h3>
      <DiffList lines={vm.diffPreview} />
      <div className="row-actions">
        {!validated && (
          <button className="btn primary" onClick={vm.validatePeriod} disabled={vm.busy !== null}>
            Valider la version {plan.version.label}
          </button>
        )}
        {vm.allDiffLines.length > vm.diffPreview.length || vm.showFullDiff ? (
          <button className="btn secondary" onClick={vm.toggleFullDiff}>
            {vm.showFullDiff ? "Réduire le diff" : `Voir tout le diff (${plan.diff.changes.length} séances)`}
          </button>
        ) : null}
      </div>
    </>
  );
});

const STRATEGY: Record<string, string> = {
  same_slots: "Le vacataire reprend exactement les créneaux : aucune séance ne bouge.",
  moved_absent_lessons: "Seules les séances de l'enseignant absent ont bougé ; tout le reste est resté épinglé.",
  minimal_change: "D'autres séances ont dû bouger : le moteur a minimisé le nombre de changements.",
};

function Kpi({ label, value }: { label: string; value: number }) {
  return (
    <div className="card kpi">
      <div className="kpi-label">{label}</div>
      <div className="kpi-value">{value}</div>
    </div>
  );
}

const DeclareForm = observer(function DeclareForm({ vm, onDone }: { vm: AbsencesViewModel; onDone: () => void }) {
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
    <form className="card panel declare-form" onSubmit={submit} aria-label="Déclarer une absence">
      <label>
        Enseignant
        <select value={teacher} onChange={(e) => setTeacher(e.target.value ? Number(e.target.value) : "")} required>
          <option value="">Choisir…</option>
          {vm.instance?.teachers.map((t) => (
            <option key={t.id} value={t.id}>
              {t.name}
            </option>
          ))}
        </select>
      </label>
      <label>
        Du
        <input type="date" value={first} onChange={(e) => setFirst(e.target.value)} required />
      </label>
      <label>
        Au (inclus)
        <input type="date" value={last} min={first} onChange={(e) => setLast(e.target.value)} />
      </label>
      <label className="grow">
        Motif (interne, jamais transmis à l'IA)
        <input value={reason} onChange={(e) => setReason(e.target.value)} placeholder="Formation, événement familial…" />
      </label>
      <div className="row-actions">
        <button className="btn primary" disabled={vm.busy !== null}>
          Déclarer
        </button>
        <button type="button" className="btn ghost" onClick={onDone}>
          Annuler
        </button>
      </div>
    </form>
  );
});
