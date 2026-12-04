import { observer } from "mobx-react-lite";
import { useEffect } from "react";
import type { AssistantViewModel, Cell, WeekViewModel } from "@edt/viewmodels";
import { dayName } from "@edt/core";
import { AssistantPanel } from "../components/AssistantPanel";
import { Banner } from "../components/Banner";
import { useT } from "../i18n";

export const WeekPage = observer(function WeekPage({
  vm,
  assistant,
  validatorReady,
}: {
  vm: WeekViewModel;
  assistant: AssistantViewModel;
  validatorReady: boolean;
}) {
  useEffect(() => {
    if (!vm.instance && vm.busy !== "load") void vm.load();
  }, [vm]);

  const t = useT();
  const w = t.week;
  const cls = vm.currentClass;
  const ind = vm.indicators;
  return (
    <>
      <header className="page-header">
        <div>
          <div className="kicker">{w.kicker}</div>
          <h1>
            {cls ? w.classTitle(cls.code) : w.title}
            {cls && <span className="muted"> · {w.students(cls.size)}</span>}
          </h1>
        </div>
        <div className="actions">
          {vm.exportUrl ? (
            <a className="btn secondary" href={vm.exportUrl} download>
              {w.exportCsv}
            </a>
          ) : (
            <button className="btn secondary" disabled>
              {w.exportCsv}
            </button>
          )}
          {vm.version && vm.isDraft && (
            <button className="btn secondary" onClick={vm.validateVersion} disabled={vm.busy !== null}>
              {t.common.validateVersion(vm.version.label)}
            </button>
          )}
          <button className="btn primary" onClick={() => vm.solve()} disabled={vm.busy !== null}>
            {vm.solveLabel}
          </button>
        </div>
      </header>

      {vm.error && <Banner kind="error" text={vm.error} onClose={vm.dismiss} />}
      {vm.notice && <Banner kind="notice" text={vm.notice} onClose={vm.dismiss} />}

      <div className="chips" role="group" aria-label={w.classGroup}>
        {vm.classes.map((c) => (
          <button key={c.id} className="chip" aria-pressed={c.selected} onClick={() => vm.selectClass(c.id)}>
            {c.code}
          </button>
        ))}
      </div>

      <div className="kpis">
        <Kpi label={w.kpiHard} value={w.violations(ind.hardViolations)} tone={ind.hardViolations ? "bad" : "good"} />
        <Kpi label={w.kpiSoft} value={ind.softPenalty == null ? "—" : w.points(ind.softPenalty)} />
        <Kpi label={w.kpiEngine} value={`${ind.backend} · ${ind.solveTime}`} />
        <Kpi label={w.kpiVersion} value={ind.version} />
      </div>

      <div className="split">
        <section className="card grid-card" aria-label={w.gridAria}>
          {!vm.version && vm.busy !== "load" ? (
            <div className="empty">
              <p>{w.empty}</p>
              <button className="btn primary" onClick={() => vm.solve()} disabled={vm.busy !== null}>
                {vm.solveLabel}
              </button>
            </div>
          ) : (
            <div className="week-grid" role="grid" aria-busy={vm.busy !== null}>
              <div style={{ gridRow: 1, gridColumn: 1 }} />
              {vm.days.map((d, i) => (
                <div key={d} className="day-head" role="columnheader" style={{ gridColumn: i + 2 }}>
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
              {w.moveHint}
              {validatorReady ? w.moveHintColors : ""}.{" "}
              <button className="link" onClick={vm.cancelMove}>
                {t.common.cancel}
              </button>
            </p>
          )}
        </section>

        <aside className="side">
          <section className="card panel">
            <h2>{w.selected}</h2>
            {vm.selected ? (
              <>
                <div className="sel-subject">{vm.selected.subject}</div>
                <div className="sel-meta">
                  {vm.selected.when}
                  <br />
                  {vm.selected.teacher} · {vm.selected.room}
                </div>
                <div className={vm.selected.capacityOk ? "ok" : "bad"}>
                  {vm.selected.capacityOk ? w.roomOk : w.roomSmall} :{" "}
                  {w.capacity(vm.selected.capacity, vm.selected.capacityOk, vm.selected.students)}
                </div>
                <div className="row-actions">
                  <button className="btn soft" onClick={vm.togglePin} disabled={!vm.isDraft || vm.busy !== null}>
                    {vm.selected.pinned ? w.unpin : w.pin}
                  </button>
                  <button
                    className="btn soft"
                    onClick={vm.moving ? vm.cancelMove : vm.startMove}
                    disabled={!vm.isDraft || vm.busy !== null}
                  >
                    {vm.moving ? w.cancelMove : w.move}
                  </button>
                </div>
                {!vm.isDraft && <p className="muted small">{w.validatedHint}</p>}
              </>
            ) : (
              <p className="muted">{w.clickHint}</p>
            )}
          </section>

          {vm.violations.length > 0 && (
            <section className="card panel">
              <h2>{w.violationsTitle}</h2>
              <ul className="violations">
                {vm.violations.slice(0, 8).map((v, i) => (
                  <li key={i}>{v.type}</li>
                ))}
              </ul>
            </section>
          )}

          <AssistantPanel vm={assistant} conflict={vm.conflict} />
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
  const w = useT().week;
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
                {c.pinned && <span className="pin">{w.pinned}</span>}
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
              aria-label={w.moveHere(`${dayName(c.slot.day, vm.lang)} ${time}`, c.target === "conflict")}
            />
          );
        }
        return <div key={j} className={`slot ${c.kind}`} style={{ gridRow, gridColumn }} aria-hidden="true" />;
      })}
    </>
  );
});
