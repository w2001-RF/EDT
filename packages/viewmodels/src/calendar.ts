// ViewModel of the "Calendrier annuel" screen.
import { makeAutoObservable, runInAction } from "mobx";
import { unwrap, type AnnualReport, type ApiClient, type CalendarView, type DayKind, type Instance } from "@edt/api-client";
import { DAY_KINDS, dayKindLabel, formatGap, formatHours, messages, monthLabel, type Lang } from "@edt/core";

export interface VolumeRow {
  subject: string;
  target: string;
  planned: string;
  gap: string;
  /** Positive gap: the class gets less than the target. */
  short: boolean;
  /** "Fériés 4 h · Ramadan 6 h" */
  causes: string;
}

/** Lost-hour causes of a volume line, in display order. */
const CAUSES = ["lost_holidays", "lost_provisional", "lost_exceptional", "lost_ramadan", "lost_absences"] as const satisfies readonly (keyof AnnualReport["lines"][number])[];

export interface TimelineDay {
  date: string;
  day: number;
  kind: DayKind;
  tip: string;
}

export interface TimelineMonth {
  label: string;
  days: TimelineDay[];
}

export class CalendarViewModel {
  calendar: CalendarView | null = null;
  annual: AnnualReport | null = null;
  instance: Instance | null = null;
  classId: number | null = null;
  loading = false;
  busy = false;
  error: string | null = null;
  notice: string | null = null;
  lang: Lang = "fr";

  constructor(private readonly api: ApiClient) {
    makeAutoObservable<CalendarViewModel, "api">(this, { api: false }, { autoBind: true });
  }

  setLang(lang: Lang): void {
    this.lang = lang;
  }

  private async reloadAnnual(): Promise<void> {
    const annual = await this.api.GET("/api/calendar/annual");
    runInAction(() => (this.annual = annual.response.status === 404 ? null : unwrap(annual)));
  }

  private async edit(action: () => Promise<CalendarView>, notice: string): Promise<boolean> {
    this.busy = true;
    this.error = null;
    this.notice = null;
    try {
      const calendar = await action();
      runInAction(() => {
        this.calendar = calendar;
        this.notice = notice;
      });
      await this.reloadAnnual();
      return true;
    } catch (e) {
      runInAction(() => (this.error = e instanceof Error ? e.message : String(e)));
      return false;
    } finally {
      runInAction(() => (this.busy = false));
    }
  }

  /** "Ajouter un jour exceptionnel". */
  addExceptionalDay(date: string, label: string): Promise<boolean> {
    return this.edit(
      async () => unwrap(await this.api.POST("/api/calendar/exceptional-days", { body: { date, label } })),
      messages(this.lang).calendar.dayAdded(label),
    );
  }

  /** Confirms a lunar holiday, `shiftDays` from its provisional date. */
  confirmHoliday(label: string, shiftDays: number): Promise<boolean> {
    return this.edit(
      async () =>
        unwrap(await this.api.POST("/api/calendar/holidays/confirm", { body: { label, shift_days: shiftDays } })),
      messages(this.lang).calendar.holidayConfirmed(label),
    );
  }

  async load(): Promise<void> {
    this.loading = true;
    this.error = null;
    try {
      const calendar = unwrap(await this.api.GET("/api/calendar"));
      const instance = unwrap(await this.api.GET("/api/instance"));
      const annual = await this.api.GET("/api/calendar/annual");
      runInAction(() => {
        this.calendar = calendar;
        this.instance = instance;
        this.annual = annual.response.status === 404 ? null : unwrap(annual);
        this.classId ??= instance.classes[0]?.id ?? null;
      });
    } catch (e) {
      runInAction(() => (this.error = e instanceof Error ? e.message : String(e)));
    } finally {
      runInAction(() => (this.loading = false));
    }
  }

  selectClass(id: number): void {
    this.classId = id;
  }

  /** One row per month, one cell per day. */
  get months(): TimelineMonth[] {
    const out: TimelineMonth[] = [];
    for (const d of this.calendar?.days ?? []) {
      const [y, m, day] = d.date.split("-").map(Number) as [number, number, number];
      const label = monthLabel(y, m - 1, this.lang);
      let month = out[out.length - 1];
      if (!month || month.label !== label) {
        month = { label, days: [] };
        out.push(month);
      }
      month.days.push({
        date: d.date,
        day,
        kind: d.kind,
        tip: `${day} ${label} · ${d.label ?? dayKindLabel(d.kind, this.lang)}`,
      });
    }
    return out;
  }

  get legend() {
    const used = new Set((this.calendar?.days ?? []).map((d) => d.kind));
    return (Object.keys(DAY_KINDS) as DayKind[])
      .filter((k) => used.has(k))
      .map((k) => ({ kind: k, ...DAY_KINDS[k], label: dayKindLabel(k, this.lang) }));
  }

  get teachingDays(): number {
    return (this.calendar?.days ?? []).filter((d) => d.kind === "teaching" || d.kind === "ramadan_teaching").length;
  }

  /** Lunar holidays still to be confirmed, with their provisional dates. */
  get provisional(): { label: string; dates: string }[] {
    const groups = new Map<string, string[]>();
    for (const d of this.calendar?.days ?? []) {
      if (d.kind === "provisional_holiday") groups.set(d.label ?? "?", [...(groups.get(d.label ?? "?") ?? []), d.date]);
    }
    return (this.calendar?.provisional ?? [...groups.keys()]).map((label) => ({
      label,
      dates: (groups.get(label) ?? []).join(" – "),
    }));
  }

  /** Annual volume of the selected class, per subject: target, planned, gap and causes. */
  get volumes(): VolumeRow[] {
    if (!this.annual || !this.instance || this.classId == null) return [];
    const lang = this.lang;
    const causes = messages(lang).calendar.causes;
    return this.annual.lines
      .filter((v) => v.class === this.classId)
      .map((v) => {
        const gap = v.target_minutes - v.planned_minutes;
        return {
          subject: this.instance!.subjects.find((s) => s.id === v.subject)?.name ?? "?",
          target: formatHours(v.target_minutes, lang),
          planned: formatHours(v.planned_minutes, lang),
          gap: formatGap(gap, lang),
          short: gap >= 30,
          causes: CAUSES.filter((k) => v[k] >= 30)
            .map((k) => `${causes[k]} ${formatHours(v[k], lang)}`)
            .join(" · "),
        };
      });
  }

  get periodVersions(): number {
    return this.annual?.period_versions.length ?? 0;
  }
}
