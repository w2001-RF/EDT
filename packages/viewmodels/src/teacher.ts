// ViewModels of the teachers' mobile app (phase 5): "Ma journée", "Semaine",
// "Remplacement proposé", "Absence" and "Profil". No UI code: the React
// Native views only display these and forward the taps.
import { makeAutoObservable, runInAction } from "mobx";
import {
  unwrap,
  type ApiClient,
  type Instance,
  type Lang,
  type Proposal,
  type TeacherDay,
  type TeacherSession,
  type TeacherWeek,
} from "@edt/api-client";
import { DEFAULT_GRID, messages, slotEnd, slotStart, subjectColor } from "@edt/core";

/** Today in the phone's time zone, as an ISO date (`2026-09-14`). */
export function todayIso(now: Date = new Date()): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

export function isIsoDate(value: string): boolean {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return false;
  const d = new Date(`${value}T00:00:00Z`);
  return !Number.isNaN(d.getTime()) && d.toISOString().startsWith(value);
}

/** "Lundi 14 septembre" from an ISO date. */
export function longDate(iso: string, lang: Lang = "fr"): string {
  const m = messages(lang);
  const d = new Date(`${iso}T00:00:00Z`);
  const weekday = d.getUTCDay() === 0 ? m.dayKinds.sunday : (m.format.days[d.getUTCDay() - 1] ?? "");
  return m.mobile.longDate(weekday, d.getUTCDate(), m.mobile.monthsLong[d.getUTCMonth()] ?? "");
}

/** Inside Arabic text: keeps "10:00 – 11:00" in order (left-to-right isolate). */
function ltrIn(lang: Lang, s: string): string {
  return lang === "ar" ? `\u2066${s}\u2069` : s;
}

/** Inside Arabic text: free text typed by someone (often French) keeps its own direction. */
function autoIn(lang: Lang, s: string): string {
  return lang === "ar" ? `\u2068${s}\u2069` : s;
}

/** Stable key of a proposal (one dated session of one absence). */
export function proposalKey(p: Pick<Proposal, "absence" | "date" | "lesson">): string {
  return `${p.absence}:${p.date}:${p.lesson}`;
}

/** Proposals not seen before, to notify (the app keeps the keys it showed). */
export function newProposals(seen: ReadonlySet<string>, proposals: Proposal[]): Proposal[] {
  return proposals.filter((p) => !seen.has(proposalKey(p)));
}

/** Names of the school's classes, subjects and rooms. */
class Names {
  constructor(private readonly instance: Instance | null) {}

  get grid() {
    return this.instance?.grid ?? DEFAULT_GRID;
  }

  cls(id: number): string {
    return this.instance?.classes.find((c) => c.id === id)?.code ?? `#${id}`;
  }

  subject(id: number): string {
    return this.instance?.subjects.find((s) => s.id === id)?.name ?? `#${id}`;
  }

  room(id: number): string {
    return this.instance?.rooms.find((r) => r.id === id)?.name ?? `#${id}`;
  }

  time(start: { index: number }, duration: number): string {
    return `${slotStart(this.grid, start.index)} – ${slotEnd(this.grid, start.index, duration)}`;
  }
}

export interface DaySessionRow {
  key: string;
  time: string;
  subject: string;
  /** "1AC-A · Salle 101" */
  place: string;
  /** Cover, absence or pending answer; null for an ordinary lesson. */
  note: string | null;
  tone: "normal" | "cover" | "pending" | "absent";
  color: { background: string; color: string };
}

export interface DayView {
  date: string;
  title: string;
  /** Break or holiday name on a day without classes. */
  off: string | null;
  rows: DaySessionRow[];
  isToday: boolean;
}

export interface ProposalCard {
  key: string;
  kicker: string;
  what: string;
  when: string;
  room: string;
  replacing: string;
  more: string | null;
}

/** Display of a teacher's week and their pending covers, from the API. */
export class TeacherViewModel {
  instance: Instance | null = null;
  week: TeacherWeek | null = null;
  proposals: Proposal[] = [];
  loading = false;
  error: string | null = null;
  lang: Lang = "fr";
  /** The day shown by "Ma journée" (ISO). */
  date: string;

  constructor(
    private readonly api: ApiClient,
    readonly teacher: number,
    date: string = todayIso(),
  ) {
    this.date = date;
    makeAutoObservable<TeacherViewModel, "api">(this, { api: false }, { autoBind: true });
  }

  setLang(lang: Lang): void {
    this.lang = lang;
  }

  get m() {
    return messages(this.lang).mobile;
  }

  private get names(): Names {
    return new Names(this.instance);
  }

  /** Loads the school's names (once), the week of `date` and the pending covers. */
  async load(): Promise<void> {
    this.loading = true;
    this.error = null;
    try {
      const instance = this.instance ?? unwrap(await this.api.GET("/api/instance"));
      const [week, proposals] = await Promise.all([
        this.api.GET("/api/teachers/{id}/week", {
          params: { path: { id: this.teacher }, query: { date: this.date } },
        }),
        this.api.GET("/api/teachers/{id}/proposals", {
          params: { path: { id: this.teacher }, query: { from: this.date } },
        }),
      ]);
      runInAction(() => {
        this.instance = instance;
        this.week = unwrap(week);
        this.proposals = unwrap(proposals);
      });
    } catch (e) {
      runInAction(() => (this.error = e instanceof Error ? e.message : String(e)));
    } finally {
      runInAction(() => (this.loading = false));
    }
  }

  // ------------------------------------------------------------ derived state

  get greeting(): string {
    return this.week ? this.m.hello(this.week.name) : "";
  }

  get dateTitle(): string {
    return longDate(this.date, this.lang);
  }

  get today(): DayView | null {
    const day = this.week?.days.find((d) => d.date === this.date);
    return day ? this.dayView(day) : null;
  }

  /** "4 séances aujourd'hui": sessions actually taught (not those the
   * teacher is absent from, nor covers still waiting for their answer). */
  get sessionCount(): string {
    const day = this.today;
    if (!day) return "";
    if (day.off) return this.m.noClasses(day.off);
    return this.m.sessionsToday(day.rows.filter((r) => r.tone === "normal" || r.tone === "cover").length);
  }

  get weekLoad(): string {
    return this.week ? this.m.load(this.week.week_hours, this.week.max_weekly_hours) : "";
  }

  /** 0 to 1, for the load bar. */
  get weekRatio(): number {
    const w = this.week;
    return w && w.max_weekly_hours > 0 ? Math.min(1, w.week_hours / w.max_weekly_hours) : 0;
  }

  get days(): DayView[] {
    return (this.week?.days ?? []).map((d) => this.dayView(d));
  }

  /** The navy card on "Ma journée": the first pending cover. */
  get proposalCard(): ProposalCard | null {
    const p = this.proposals[0];
    if (!p) return null;
    const n = this.names;
    const others = this.proposals.length - 1;
    return {
      key: proposalKey(p),
      kicker: this.m.proposalKicker,
      what: `${this.subjectOf(p)} · ${n.cls(p.class)}`,
      when: `${longDate(p.date, this.lang)} · ${ltrIn(this.lang, n.time(p.start, p.duration))}`,
      room: n.room(p.room),
      replacing: this.m.replacing(p.absent_teacher),
      more: others > 0 ? this.m.more(others) : null,
    };
  }

  proposal(key: string): Proposal | undefined {
    return this.proposals.find((p) => proposalKey(p) === key);
  }

  /** Text of the notification for a new proposal. */
  notification(p: Proposal): { title: string; body: string } {
    const n = this.names;
    return {
      title: this.m.notifTitle,
      body: this.m.notifBody(`${this.subjectOf(p)} · ${n.cls(p.class)}`, `${longDate(p.date, this.lang)} ${ltrIn(this.lang, n.time(p.start, p.duration))}`),
    };
  }

  private subjectOf(p: Proposal): string {
    return p.cover.kind === "study" ? messages(this.lang).absences.study : this.names.subject(p.subject);
  }

  private dayView(day: TeacherDay): DayView {
    const off = day.sessions.length === 0 && day.kind !== "teaching" && day.kind !== "ramadan_teaching";
    return {
      date: day.date,
      title: longDate(day.date, this.lang),
      off: off ? (day.label ?? messages(this.lang).dayKinds[day.kind]) : null,
      rows: day.sessions.map((s) => this.row(day.date, s)),
      isToday: day.date === this.date,
    };
  }

  private row(date: string, s: TeacherSession): DaySessionRow {
    const n = this.names;
    const c = s.covering;
    let note: string | null = null;
    let tone: DaySessionRow["tone"] = "normal";
    if (s.absent) {
      note = this.m.absent;
      tone = "absent";
    } else if (c) {
      note = c.status === "proposed" ? this.m.pending : c.study ? this.m.studyCovering(c.absent_teacher) : this.m.covering(c.absent_teacher);
      tone = c.status === "proposed" ? "pending" : "cover";
    }
    return {
      key: `${date}-${s.lesson}-${c ? "c" : "o"}`,
      time: n.time(s.start, s.duration),
      subject: c?.study ? messages(this.lang).absences.study : n.subject(s.subject),
      place: `${n.cls(s.class)} · ${n.room(s.room)}`,
      note,
      tone,
      color: subjectColor(s.subject),
    };
  }
}

export type AnswerState = "idle" | "sending" | "accepted" | "declined" | "declined_study";

/** "Remplacement proposé": why this teacher, and their answer. */
export class ProposalViewModel {
  state: AnswerState = "idle";
  error: string | null = null;
  lang: Lang = "fr";

  constructor(
    private readonly api: ApiClient,
    readonly teacher: number,
    readonly proposal: Proposal,
    private readonly instance: Instance | null,
  ) {
    makeAutoObservable<ProposalViewModel, "api" | "instance">(
      this,
      { api: false, instance: false, proposal: false },
      { autoBind: true },
    );
  }

  setLang(lang: Lang): void {
    this.lang = lang;
  }

  get m() {
    return messages(this.lang).mobile;
  }

  private get names(): Names {
    return new Names(this.instance);
  }

  get isStudy(): boolean {
    return this.proposal.cover.kind === "study";
  }

  get title(): string {
    const p = this.proposal;
    return `${this.isStudy ? messages(this.lang).absences.study : this.names.subject(p.subject)} · ${this.names.cls(p.class)}`;
  }

  get when(): string {
    const p = this.proposal;
    return `${longDate(p.date, this.lang)} · ${ltrIn(this.lang, this.names.time(p.start, p.duration))}`;
  }

  get room(): string {
    return this.names.room(this.proposal.room);
  }

  get replacing(): string {
    return this.m.replacing(this.proposal.absent_teacher);
  }

  /** Why the engine chose this teacher. */
  get reasons(): string[] {
    const p = this.proposal;
    const out: string[] = [];
    if (this.isStudy) out.push(this.m.reasonStudy);
    else if (p.qualified) out.push(this.m.reasonQualified);
    out.push(this.m.reasonFree);
    out.push(p.least_loaded ? this.m.reasonLeast(p.week_hours, p.max_weekly_hours) : this.m.reasonLoad(p.week_hours, p.max_weekly_hours));
    return out;
  }

  get instructions(): string {
    const text = this.proposal.instructions?.trim();
    return text ? autoIn(this.lang, text) : this.m.noInstructions;
  }

  get answered(): boolean {
    return this.state === "accepted" || this.state === "declined" || this.state === "declined_study";
  }

  /** Confirmation shown after the answer. */
  get outcome(): { text: string; tone: "ok" | "info" } | null {
    if (this.state === "accepted") return { text: this.m.accepted, tone: "ok" };
    if (this.state === "declined") return { text: this.m.declined, tone: "info" };
    if (this.state === "declined_study") return { text: this.m.declinedStudy, tone: "info" };
    return null;
  }

  accept(): Promise<void> {
    return this.answer(true);
  }

  decline(): Promise<void> {
    return this.answer(false);
  }

  private async answer(accept: boolean): Promise<void> {
    if (this.state !== "idle") return;
    const p = this.proposal;
    this.state = "sending";
    this.error = null;
    try {
      const out = unwrap(
        await this.api.POST("/api/teachers/{id}/proposals/answer", {
          params: { path: { id: this.teacher } },
          body: { absence: p.absence, date: p.date, lesson: p.lesson, accept },
        }),
      );
      runInAction(() => {
        if (out.accepted) this.state = "accepted";
        else this.state = out.next?.kind === "study" && out.next.supervisor == null ? "declined_study" : "declined";
      });
    } catch (e) {
      runInAction(() => {
        this.state = "idle";
        this.error = e instanceof Error ? e.message : String(e);
      });
    }
  }
}

/** "Absence": the teacher declares their own absence. */
export class AbsenceRequestViewModel {
  first: string;
  last: string;
  reason = "";
  instructions = "";
  sending = false;
  error: string | null = null;
  notice: string | null = null;
  lang: Lang = "fr";

  constructor(
    private readonly api: ApiClient,
    readonly teacher: number,
    today: string = todayIso(),
  ) {
    this.first = today;
    this.last = today;
    makeAutoObservable<AbsenceRequestViewModel, "api">(this, { api: false }, { autoBind: true });
  }

  setLang(lang: Lang): void {
    this.lang = lang;
  }

  get m() {
    return messages(this.lang).mobile;
  }

  set(field: "first" | "last" | "reason" | "instructions", value: string): void {
    this[field] = value;
    this.notice = null;
  }

  get canSend(): boolean {
    return !this.sending && isIsoDate(this.first.trim()) && isIsoDate(this.last.trim());
  }

  async submit(): Promise<boolean> {
    const first = this.first.trim();
    const last = this.last.trim();
    if (!isIsoDate(first) || !isIsoDate(last)) {
      this.error = this.m.badDate;
      return false;
    }
    this.sending = true;
    this.error = null;
    this.notice = null;
    try {
      const detail = unwrap(
        await this.api.POST("/api/absences", {
          body: {
            teacher: this.teacher,
            first,
            last,
            reason: this.reason.trim() || null,
            instructions: this.instructions.trim() || null,
          },
        }),
      );
      runInAction(() => {
        this.notice = this.m.absenceSent(detail.summary.sessions);
        this.reason = "";
        this.instructions = "";
      });
      return true;
    } catch (e) {
      runInAction(() => (this.error = e instanceof Error ? e.message : String(e)));
      return false;
    } finally {
      runInAction(() => (this.sending = false));
    }
  }
}

/** What the app remembers on the phone. */
export interface MobileSettings {
  serverUrl: string;
  teacher: number | null;
  lang: Lang;
  /** Day shown instead of today (trial with the demo data); empty: today. */
  date: string;
}

export const DEFAULT_SETTINGS: MobileSettings = {
  serverUrl: "http://192.168.1.10:8080",
  teacher: null,
  lang: "fr",
  date: "",
};

/** "Profil": who am I, which server, which language. */
export class ProfileViewModel {
  draft: MobileSettings;
  teachers: { id: number; name: string }[] = [];
  loading = false;
  error: string | null = null;

  constructor(
    settings: MobileSettings,
    private readonly client: (baseUrl: string) => ApiClient,
  ) {
    this.draft = { ...settings };
    makeAutoObservable<ProfileViewModel, "client">(this, { client: false }, { autoBind: true });
  }

  get m() {
    return messages(this.draft.lang).mobile;
  }

  set<K extends keyof MobileSettings>(key: K, value: MobileSettings[K]): void {
    this.draft = { ...this.draft, [key]: value };
  }

  get dateValid(): boolean {
    return this.draft.date.trim() === "" || isIsoDate(this.draft.date.trim());
  }

  /** The settings to keep, cleaned up. */
  get settings(): MobileSettings {
    return {
      ...this.draft,
      serverUrl: this.draft.serverUrl.trim().replace(/\/+$/, ""),
      date: this.draft.date.trim(),
    };
  }

  /** Teachers of the school at `serverUrl`, to pick one's own name. */
  async loadTeachers(): Promise<void> {
    this.loading = true;
    this.error = null;
    try {
      const instance = unwrap(await this.client(this.settings.serverUrl).GET("/api/instance"));
      runInAction(() => {
        this.teachers = [...instance.teachers]
          .sort((a, b) => a.name.localeCompare(b.name, "fr"))
          .map((t) => ({ id: t.id, name: t.name }));
      });
    } catch (e) {
      runInAction(() => {
        this.teachers = [];
        this.error = this.m.unreachable(e instanceof Error ? e.message : String(e));
      });
    } finally {
      runInAction(() => (this.loading = false));
    }
  }
}
