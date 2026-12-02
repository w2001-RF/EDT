import { observer } from "mobx-react-lite";
import { useEffect } from "react";
import type { Cell, WeekViewModel } from "@edt/viewmodels";
import { dayName } from "@edt/core";
import { Banner } from "../components/Banner";

export const WeekPage = observer(function WeekPage({ vm, validatorReady }: { vm: WeekViewModel; validatorReady: boolean }) {
  useEffect(() => {
    if (!vm.instance && vm.busy !== "load") void vm.load();
  }, [vm]);

  const cls = vm.currentClass;
  const ind = vm.indicators;
  return (
    <>
      <header className="page-header">
        <div>
          <div className="kicker">Semaine type · Période 1 (7 sept. – 17 oct. 2026)</div>
          <h1>
            {cls ? `Classe ${cls.code}` : "Semaine type"}
            {cls && <span className="muted"> · {cls.size} élèves</span>}
          </h1>
        </div>
        <div className="actions">
          {vm.exportUrl ? (
            <a className="btn secondary" href={vm.exportUrl} download>
              Exporter (CSV)
            </a>
          ) : (
            <button className="btn secondary" disabled>
              Exporter (CSV)
            </button>
          )}
          {vm.version && vm.isDraft && (
            <button className="btn secondary" onClick={vm.validateVersion} disabled={vm.busy !== null}>
              Valider la version {vm.version.label}
            </button>
          )}
          <button className="btn primary" onClick={() => vm.solve()} disabled={vm.busy !== null}>
            {vm.solveLabel}
          </button>
        </div>
      </header>

      {vm.error && <Banner kind="error" text={vm.error} onClose={vm.dismiss} />}
      {vm.notice && <Banner kind="notice" text={vm.notice} onClose={vm.dismiss} />}

      <div className="chips" role="group" aria-label="Classe affichée">
        {vm.classes.map((c) => (
          <button key={c.id} className="chip" aria-pressed={c.selected} onClick={() => vm.selectClass(c.id)}>
            {c.code}
          </button>
        ))}
      </div>

      <div className="kpis">
        <Kpi label="Contraintes dures" value={`${ind.hardViolations} violation${ind.hardViolations > 1 ? "s" : ""}`} tone={ind.hardViolations ? "bad" : "good"} />
        <Kpi label="Pénalités souples" value={ind.softPenalty == null ? "—" : `${ind.softPenalty} points`} />
        <Kpi label="Moteur" value={`${ind.backend} · ${ind.solveTime}`} />
        <Kpi label="Version" value={ind.version} />
      </div>

      <div className="split">
        <section className="card grid-card" aria-label="Grille hebdomadaire">
          {!vm.version && vm.busy !== "load" ? (
            <div className="empty">
              <p>Aucun emploi du temps pour l'instant.</p>
              <button className="btn primary" onClick={() => vm.solve()} disabled={vm.busy !== null}>
                {vm.solveLabel}
              </button>
            </div>
          ) : (
            <div className="week-grid" role="grid" aria-busy={vm.busy !== null}>
              <div />
              {vm.days.map((d) => (
                <div key={d} className="day-head" role="columnheader">
                  {dayName(d, vm.lang)}
                </div>
              ))}
              {vm.rows.map((row, i) => (
                <Row key={i} vm={vm} time={row.time} cells={row.cells} rowIndex={i} />
              ))}
            </div>
          )}
          {vm.moving && (
            <p className="hint" role="status">
              Choisissez un créneau libre{validatorReady ? " : en vert, aucun conflit ; en rouge, conflit détecté" : ""}.{" "}
              <button className="link" onClick={vm.cancelMove}>
                Annuler
              </button>
            </p>
          )}
        </section>

        <aside className="side">
          <section className="card panel">
            <h2>Séance sélectionnée</h2>
            {vm.selected ? (
              <>
                <div className="sel-subject">{vm.selected.subject}</div>
                <div className="sel-meta">
                  {vm.selected.when}
                  <br />
                  {vm.selected.teacher} · {vm.selected.room}
                </div>
                <div className={vm.selected.capacityOk ? "ok" : "bad"}>
                  {vm.selected.capacityOk ? "Salle compatible" : "Salle trop petite"} : capacité {vm.selected.capacity}{" "}
                  {vm.selected.capacityOk ? "≥" : "<"} {vm.selected.students} élèves
                </div>
                <div className="row-actions">
                  <button className="btn soft" onClick={vm.togglePin} disabled={!vm.isDraft || vm.busy !== null}>
                    {vm.selected.pinned ? "Désépingler" : "Épingler"}
                  </button>
                  <button
                    className="btn soft"
                    onClick={vm.moving ? vm.cancelMove : vm.startMove}
                    disabled={!vm.isDraft || vm.busy !== null}
                  >
                    {vm.moving ? "Annuler le déplacement" : "Déplacer…"}
                  </button>
                </div>
                {!vm.isDraft && <p className="muted small">Version validée : créez une nouvelle version pour modifier.</p>}
              </>
            ) : (
              <p className="muted">Cliquez sur une séance de la grille.</p>
            )}
          </section>

          {vm.violations.length > 0 && (
            <section className="card panel">
              <h2>Contraintes non respectées</h2>
              <ul className="violations">
                {vm.violations.slice(0, 8).map((v, i) => (
                  <li key={i}>{v.type}</li>
                ))}
              </ul>
            </section>
          )}

          <section className="card panel">
            <h2>Assistant IA</h2>
            <p className="muted small">
              Saisie de contraintes en langage naturel et explication des conflits : prévu en phase 3 (service
              <code> ai-service</code>).
            </p>
          </section>
        </aside>
      </div>
    </>
  );
});

function Kpi({ label, value, tone }: { label: string; value: string; tone?: "good" | "bad" }) {
  return (
    <div className="card kpi">
      <div className="kpi-label">{label}</div>
      <div className={`kpi-value ${tone ?? ""}`}>{value}</div>
    </div>
  );
}

const Row = observer(function Row({
  vm,
  time,
  cells,
  rowIndex,
}: {
  vm: WeekViewModel;
  time: string;
  cells: Cell[];
  rowIndex: number;
}) {
  const gridRow = rowIndex + 2;
  return (
    <>
      <div className="time" style={{ gridRow }}>
        {time}
      </div>
      {cells.map((c, j) => {
        const gridColumn = j + 2;
        if (c.kind === "covered") return null;
        if (c.kind === "session") {
          return (
            <button
              key={j}
              className={`session${c.selected ? " selected" : ""}${c.pinned ? " pinned" : ""}`}
              style={{ gridRow: `${gridRow} / span ${c.span}`, gridColumn, background: c.background, color: c.color }}
              aria-pressed={c.selected}
              onClick={() => vm.selectSession(c.lesson)}
            >
              <span className="s-subject">
                {c.subject}
                {c.pinned && <span className="pin"> · épinglée</span>}
              </span>
              <span className="s-meta">
                {c.teacher} · {c.room}
              </span>
            </button>
          );
        }
        if (c.kind === "free" && vm.moving) {
          return (
            <button
              key={j}
              className={`slot target ${c.target ?? ""}`}
              style={{ gridRow, gridColumn }}
              onClick={() => vm.moveTo(c.slot)}
              aria-label={`Déplacer ici : ${dayName(c.slot.day, vm.lang)} ${time}${c.target === "conflict" ? " (conflit)" : ""}`}
            />
          );
        }
        return <div key={j} className={`slot ${c.kind}`} style={{ gridRow, gridColumn }} aria-hidden="true" />;
      })}
    </>
  );
});
