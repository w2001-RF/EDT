// ViewModel of the "Absences et remplacements" screen.
import { makeAutoObservable, runInAction } from "mobx";
import {
  unwrap,
  type AbsenceDetail,
  type AbsenceStatus,
  type AbsenceSummary,
  type ApiClient,
  type Cover,
  type CoverOption,
  type Instance,
  type Lang,
  type NewAbsence,
  type SubstituteAdvice,
  type SessionCover,
} from "@edt/api-client";
import { DEFAULT_GRID, formatDate, formatSpan, slotEnd, slotStart } from "@edt/core";
import { diffLines, diffSummary, type DiffLine } from "./diff";

export const ABSENCE_STATUS: Record<AbsenceStatus, { label: string; tone: "danger" | "info" | "ok" }> = {
  to_cover: { label: "À couvrir", tone: "danger" },
  period_created: { label: "Période créée", tone: "info" },
  covered: { label: "Couverte", tone: "ok" },
};

/** Lines of the diff shown before "Voir tout le diff". */
export const DIFF_PREVIEW = 6;

export interface AbsenceCard {
  id: number;
  teacher: string;
  /** "Événement familial · 2 jours" */
  detail: string;
  dates: string;
  status: { label: string; tone: "danger" | "info" | "ok" };
  progress: string;
  selected: boolean;
}

export interface OptionRow {
  key: string;
  option: CoverOption;
  label: string;
  detail: string;
  assigned: boolean;
}

export interface SessionRow {
  key: string;
  session: SessionCover;
  when: string;
  what: string;
  cover: string | null;
  options: OptionRow[];
}

export class AbsencesViewModel {
  absences: AbsenceSummary[] = [];
  detail: AbsenceDetail | null = null;
  instance: Instance | null = null;
  selectedId: number | null = null;
  loading = false;
  busy: string | null = null;
  error: string | null = null;
  notice: string | null = null;
  /** Name of the temporary teacher for a long absence. */
  substituteName = "";
  showFullDiff = false;
  /** On a long absence, cover session by session instead of creating a period. */
  coverBySession = false;
  /** Recommendation of the AI assistant on the covers (the reason is never sent). */
  advice: SubstituteAdvice | null = null;

  constructor(private readonly api: ApiClient) {
    makeAutoObservable<AbsencesViewModel, "api">(this, { api: false }, { autoBind: true });
  }

  private async run(label: string, action: () => Promise<void>): Promise<void> {
    this.busy = label;
    this.error = null;
    this.notice = null;
    try {
      await action();
    } catch (e) {
      runInAction(() => (this.error = e instanceof Error ? e.message : String(e)));
    } finally {
      runInAction(() => (this.busy = null));
    }
  }

  async load(): Promise<void> {
    this.loading = true;
    await this.run("load", async () => {
      const instance = unwrap(await this.api.GET("/api/instance"));
      const absences = unwrap(await this.api.GET("/api/absences"));
      runInAction(() => {
        this.instance = instance;
        this.absences = absences;
      });
      const first = this.selectedId ?? absences[0]?.id;
      if (first != null) await this.fetchDetail(first);
    });
    runInAction(() => (this.loading = false));
  }

  private async fetchDetail(id: number): Promise<void> {
    const detail = unwrap(await this.api.GET("/api/absences/{id}", { params: { path: { id } } }));
    runInAction(() => this.show(detail));
  }

  /** Shows a detail and refreshes its card in the list. */
  private show(detail: AbsenceDetail): void {
    this.detail = detail;
    this.selectedId = detail.summary.id;
    this.showFullDiff = false;
    const i = this.absences.findIndex((a) => a.id === detail.summary.id);
    if (i >= 0) this.absences[i] = detail.summary;
    else this.absences.unshift(detail.summary);
    this.substituteName ||= `Vacataire (${detail.summary.teacher_name})`;
  }

  async select(id: number): Promise<void> {
    if (id === this.selectedId && this.detail) return;
    this.substituteName = "";
    this.coverBySession = false;
    this.advice = null;
    await this.run("select", () => this.fetchDetail(id));
  }

  async assign(session: SessionCover, cover: Cover): Promise<void> {
    const id = this.selectedId;
    if (id == null) return;
    await this.run("assign", async () => {
      const detail = unwrap(
        await this.api.PUT("/api/absences/{id}/covers", {
          params: { path: { id } },
          body: { date: session.date, lesson: session.lesson, cover },
        }),
      );
      runInAction(() => {
        this.show(detail);
        this.notice = `Affecté : ${this.coverLabel(cover)}.`;
      });
    });
  }

  async autoCover(): Promise<void> {
    const id = this.selectedId;
    if (id == null) return;
    await this.run("auto", async () => {
      const detail = unwrap(await this.api.POST("/api/absences/{id}/auto-cover", { params: { path: { id } } }));
      runInAction(() => {
        this.show(detail);
        this.notice = `${detail.summary.covered} / ${detail.summary.sessions} séance(s) couverte(s).`;
      });
    });
  }

  setSubstituteName(name: string): void {
    this.substituteName = name;
  }

  /** Long absence: new period with a temporary teacher, re-solved with minimal changes. */
  async planPeriod(): Promise<void> {
    const id = this.selectedId;
    const name = this.substituteName.trim();
    if (id == null) return;
    if (!name) {
      this.error = "Indiquez le nom du vacataire.";
      return;
    }
    await this.run("period", async () => {
      const detail = unwrap(
        await this.api.POST("/api/absences/{id}/period", {
          params: { path: { id } },
          body: { substitute: { kind: "new", name } },
        }),
      );
      runInAction(() => {
        this.show(detail);
        this.notice = `Version ${detail.period?.version.label ?? ""} créée (brouillon) : relisez le diff puis validez-la.`;
      });
    });
  }

  /** "Valider la version": the period version comes into effect. */
  async validatePeriod(): Promise<void> {
    const version = this.detail?.period?.version;
    const id = this.selectedId;
    if (!version || id == null) return;
    await this.run("validate", async () => {
      unwrap(await this.api.POST("/api/timetables/{id}/validate", { params: { path: { id: version.id } } }));
      await this.fetchDetail(id);
      runInAction(() => (this.notice = `${version.label} validée : elle s'applique du ${this.periodDates}.`));
    });
  }

  async declare(absence: NewAbsence): Promise<boolean> {
    let ok = false;
    await this.run("declare", async () => {
      const detail = unwrap(await this.api.POST("/api/absences", { body: absence }));
      runInAction(() => {
        this.substituteName = "";
        this.show(detail);
        this.notice = "Absence déclarée.";
      });
      ok = true;
    });
    return ok;
  }

  async askAdvice(lang: Lang = "fr"): Promise<void> {
    const id = this.selectedId;
    if (id == null) return;
    await this.run("advice", async () => {
      const advice = unwrap(
        await this.api.POST("/api/absences/{id}/advice", { params: { path: { id }, query: { lang } } }),
      );
      runInAction(() => (this.advice = advice));
    });
  }

  /** Draft messages of the recommendation, with the substitute's name. */
  get notifications(): { teacher: string; message: string }[] {
    return (this.advice?.notifications ?? []).map((n) => ({ teacher: this.teacherName(n.teacher), message: n.message }));
  }

  toggleFullDiff(): void {
    this.showFullDiff = !this.showFullDiff;
  }

  setCoverBySession(on: boolean): void {
    this.coverBySession = on;
  }

  // ------------------------------------------------------------ derived state

  teacherName(id: number | null | undefined): string {
    return this.instance?.teachers.find((t) => t.id === id)?.name ?? (id == null ? "" : `#${id}`);
  }

  coverLabel(cover: Cover): string {
    if (cover.kind === "teacher") return this.teacherName(cover.teacher);
    return cover.supervisor != null ? `Étude surveillée (${this.teacherName(cover.supervisor)})` : "Étude surveillée";
  }

  get cards(): AbsenceCard[] {
    return this.absences.map((a) => ({
      id: a.id,
      teacher: a.teacher_name,
      detail: [a.reason, formatSpan(a.first, a.last)].filter(Boolean).join(" · "),
      dates: a.first === a.last ? formatDate(a.first, true) : `${formatDate(a.first)} → ${formatDate(a.last, true)}`,
      status: ABSENCE_STATUS[a.status],
      progress: a.status === "period_created" ? "Nouvelle période" : `${a.covered} / ${a.sessions} séance(s) couverte(s)`,
      selected: a.id === this.selectedId,
    }));
  }

  get summary(): AbsenceSummary | null {
    return this.detail?.summary ?? null;
  }

  /** The screen shows the long-absence flow (period) rather than session covers. */
  get isLong(): boolean {
    const s = this.summary;
    return !!s && (s.status === "period_created" || (s.suggest_period && !this.coverBySession));
  }

  get uncovered(): number {
    const s = this.summary;
    return s ? s.sessions - s.covered : 0;
  }

  get sessionRows(): SessionRow[] {
    const instance = this.instance;
    if (!this.detail || !instance) return [];
    const grid = instance.grid ?? DEFAULT_GRID;
    return this.detail.sessions.map((s) => {
      const cls = instance.classes.find((c) => c.id === s.class)?.code ?? "?";
      const subject = instance.subjects.find((x) => x.id === s.subject)?.name ?? "?";
      const same = (c: Cover) => JSON.stringify(c) === JSON.stringify(s.cover ?? null);
      return {
        key: `${s.date}-${s.lesson}`,
        session: s,
        when: `${formatDate(s.date)} · ${slotStart(grid, s.start.index)} – ${slotEnd(grid, s.start.index, s.duration)}`,
        what: `${cls} · ${subject}`,
        cover: s.cover ? this.coverLabel(s.cover) : null,
        options: s.options.map((o, i) => ({
          key: `${i}-${JSON.stringify(o.cover)}`,
          option: o,
          label: this.coverLabel(o.cover),
          detail:
            o.cover.kind === "teacher"
              ? `Qualifié · libre · ${o.week_hours} h / ${o.max_weekly_hours} h cette semaine`
              : "La classe est encadrée ; la séance n'est pas rattrapée",
          assigned: same(o.cover),
        })),
      };
    });
  }

  get periodDates(): string {
    const p = this.detail?.period?.version.period;
    return p ? `${formatDate(p.first, true)} au ${formatDate(p.last, true)}` : "";
  }

  get periodSummary(): string {
    const d = this.detail?.period?.diff;
    return d ? diffSummary(d) : "";
  }

  get allDiffLines(): DiffLine[] {
    const d = this.detail?.period?.diff;
    return d && this.instance ? diffLines(this.instance, d) : [];
  }

  get diffPreview(): DiffLine[] {
    return this.showFullDiff ? this.allDiffLines : this.allDiffLines.slice(0, DIFF_PREVIEW);
  }

  get periodValidated(): boolean {
    return this.detail?.period?.version.status === "validated";
  }
}
