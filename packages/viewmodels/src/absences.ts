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
import { DEFAULT_GRID, formatDate, formatSpan, messages, slotEnd, slotStart } from "@edt/core";
import { diffLines, diffSummary, type DiffLine } from "./diff";

export const ABSENCE_STATUS_TONE: Record<AbsenceStatus, "danger" | "info" | "ok"> = {
  to_cover: "danger",
  period_created: "info",
  covered: "ok",
};

export function absenceStatus(status: AbsenceStatus, lang: Lang = "fr"): { label: string; tone: "danger" | "info" | "ok" } {
  return { label: messages(lang).absences.status[status], tone: ABSENCE_STATUS_TONE[status] };
}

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
  /** The cover's teacher has not answered on mobile yet. */
  pending: boolean;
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
  lang: Lang = "fr";

  constructor(private readonly api: ApiClient) {
    makeAutoObservable<AbsencesViewModel, "api">(this, { api: false }, { autoBind: true });
  }

  setLang(lang: Lang): void {
    this.lang = lang;
  }

  /** Text in the current language. */
  get m() {
    return messages(this.lang).absences;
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
    this.substituteName ||= this.m.substituteDefault(detail.summary.teacher_name);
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
        this.notice = this.m.assignedNotice(this.coverLabel(cover));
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
        this.notice = this.m.coveredNotice(detail.summary.covered, detail.summary.sessions);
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
      this.error = this.m.needSubstitute;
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
        this.notice = this.m.periodCreated(detail.period?.version.label ?? "");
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
      runInAction(() => (this.notice = this.m.periodValidated(version.label, this.periodDates)));
    });
  }

  async declare(absence: NewAbsence): Promise<boolean> {
    let ok = false;
    await this.run("declare", async () => {
      const detail = unwrap(await this.api.POST("/api/absences", { body: absence }));
      runInAction(() => {
        this.substituteName = "";
        this.show(detail);
        this.notice = this.m.declared;
      });
      ok = true;
    });
    return ok;
  }

  async askAdvice(lang: Lang = this.lang): Promise<void> {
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
    return cover.supervisor != null ? this.m.studyWith(this.teacherName(cover.supervisor)) : this.m.study;
  }

  get cards(): AbsenceCard[] {
    const lang = this.lang;
    const arrow = messages(lang).arrow;
    return this.absences.map((a) => ({
      id: a.id,
      teacher: a.teacher_name,
      detail: [a.reason, formatSpan(a.first, a.last, lang)].filter(Boolean).join(" · "),
      dates:
        a.first === a.last
          ? formatDate(a.first, true, lang)
          : `${formatDate(a.first, false, lang)} ${arrow} ${formatDate(a.last, true, lang)}`,
      status: absenceStatus(a.status, lang),
      progress: a.status === "period_created" ? this.m.newPeriod : this.m.progress(a.covered, a.sessions),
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
        when: `${formatDate(s.date, false, this.lang)} · ${slotStart(grid, s.start.index)} – ${slotEnd(grid, s.start.index, s.duration)}`,
        what: `${cls} · ${subject}`,
        cover: s.cover ? this.coverLabel(s.cover) : null,
        pending: s.cover_status === "proposed",
        options: s.options.map((o, i) => ({
          key: `${i}-${JSON.stringify(o.cover)}`,
          option: o,
          label: this.coverLabel(o.cover),
          detail:
            o.cover.kind === "teacher" ? this.m.optionTeacher(o.week_hours, o.max_weekly_hours) : this.m.optionStudy,
          assigned: same(o.cover),
        })),
      };
    });
  }

  get periodDates(): string {
    const p = this.detail?.period?.version.period;
    return p ? this.m.dateRange(formatDate(p.first, true, this.lang), formatDate(p.last, true, this.lang)) : "";
  }

  get periodSummary(): string {
    const d = this.detail?.period?.diff;
    return d ? diffSummary(d, this.lang) : "";
  }

  get allDiffLines(): DiffLine[] {
    const d = this.detail?.period?.diff;
    return d && this.instance ? diffLines(this.instance, d, this.lang) : [];
  }

  get diffPreview(): DiffLine[] {
    return this.showFullDiff ? this.allDiffLines : this.allDiffLines.slice(0, DIFF_PREVIEW);
  }

  get periodValidated(): boolean {
    return this.detail?.period?.version.status === "validated";
  }
}
