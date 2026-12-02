// ViewModel of the "Calendrier annuel" screen.
import { makeAutoObservable, runInAction } from "mobx";
import { unwrap, type AnnualReport, type ApiClient, type CalendarView, type DayKind, type Instance } from "@edt/api-client";
import { DAY_KINDS, formatHours, monthLabel } from "@edt/core";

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
  error: string | null = null;

  constructor(private readonly api: ApiClient) {
    makeAutoObservable<CalendarViewModel, "api">(this, { api: false }, { autoBind: true });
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
      const label = monthLabel(y, m - 1);
      let month = out[out.length - 1];
      if (!month || month.label !== label) {
        month = { label, days: [] };
        out.push(month);
      }
      month.days.push({
        date: d.date,
        day,
        kind: d.kind,
        tip: `${day} ${label} · ${d.label ?? DAY_KINDS[d.kind].label}`,
      });
    }
    return out;
  }

  get legend() {
    const used = new Set((this.calendar?.days ?? []).map((d) => d.kind));
    return (Object.keys(DAY_KINDS) as DayKind[])
      .filter((k) => used.has(k))
      .map((k) => ({ kind: k, ...DAY_KINDS[k] }));
  }

  get teachingDays(): number {
    return (this.calendar?.days ?? []).filter((d) => d.kind === "teaching" || d.kind === "ramadan_teaching").length;
  }

  /** Lunar holidays still to be confirmed. */
  get provisional(): { label: string; dates: string }[] {
    const groups = new Map<string, string[]>();
    for (const d of this.calendar?.days ?? []) {
      if (d.kind === "provisional_holiday") groups.set(d.label ?? "?", [...(groups.get(d.label ?? "?") ?? []), d.date]);
    }
    return [...groups].map(([label, dates]) => ({ label, dates: dates.join(" – ") }));
  }

  /** Annual hours of the selected class, per subject. */
  get volumes(): { subject: string; planned: string }[] {
    if (!this.annual || !this.instance || this.classId == null) return [];
    return this.annual.volumes
      .filter((v) => v.class === this.classId)
      .map((v) => ({
        subject: this.instance!.subjects.find((s) => s.id === v.subject)?.name ?? "?",
        planned: formatHours(v.planned_minutes),
      }));
  }
}
