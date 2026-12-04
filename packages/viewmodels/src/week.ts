// ViewModel of the "Semaine type" screen: state + commands, no UI.
import { makeAutoObservable, runInAction } from "mobx";
import {
  ApiError,
  unwrap,
  type ApiClient,
  type Conflict,
  type Instance,
  type Lesson,
  type Placement,
  type Slot,
  type VersionView,
  type Violation,
} from "@edt/api-client";
import {
  DEFAULT_GRID,
  WEEKDAYS,
  describeSlot,
  formatDuration,
  isOpen,
  messages,
  slotKey,
  slotStart,
  subjectColor,
  type Lang,
} from "@edt/core";

/** Browser-side validator (WASM build of edt-validator); optional. */
export type ValidateFn = (instance: Instance, timetable: { placements: Placement[] }) => Violation[];

export interface SessionCell {
  kind: "session";
  lesson: number;
  slot: Slot;
  /** Number of grid rows covered (2 for a two-hour block). */
  span: number;
  subject: string;
  teacher: string;
  room: string;
  background: string;
  color: string;
  pinned: boolean;
  selected: boolean;
}

export interface FreeCell {
  kind: "free" | "closed";
  slot: Slot;
  /** While moving a session: can it start here without breaking a hard constraint? */
  target?: "ok" | "conflict";
}

/** Second row of a multi-hour session: nothing to draw. */
export interface CoveredCell {
  kind: "covered";
  slot: Slot;
}

export type Cell = SessionCell | FreeCell | CoveredCell;

export interface Row {
  time: string;
  cells: Cell[];
}

export type Busy = "load" | "solve" | "save" | "validate" | null;

export class WeekViewModel {
  instance: Instance | null = null;
  view: VersionView | null = null;
  classId: number | null = null;
  selectedLesson: number | null = null;
  moving = false;
  busy: Busy = null;
  error: string | null = null;
  notice: string | null = null;
  lang: Lang = "fr";
  /** Why the last generation failed (lessons and constraints), for the assistant. */
  conflict: Conflict | null = null;

  constructor(
    private readonly api: ApiClient,
    private readonly validate?: ValidateFn,
  ) {
    makeAutoObservable<WeekViewModel, "api" | "validate">(this, { api: false, validate: false }, { autoBind: true });
  }

  // ---- loading ---------------------------------------------------------

  async load(): Promise<void> {
    this.busy = "load";
    this.error = null;
    try {
      const instance = unwrap(await this.api.GET("/api/instance"));
      const latest = await this.api.GET("/api/timetables/latest");
      runInAction(() => {
        this.instance = instance;
        this.view = latest.response.status === 404 ? null : unwrap(latest);
        this.classId ??= instance.classes[0]?.id ?? null;
      });
    } catch (e) {
      this.fail(e);
    } finally {
      runInAction(() => (this.busy = null));
    }
  }

  // ---- derived state ---------------------------------------------------

  get grid() {
    return this.instance?.grid ?? DEFAULT_GRID;
  }

  get classes() {
    return (this.instance?.classes ?? []).map((c) => ({ ...c, selected: c.id === this.classId }));
  }

  get currentClass() {
    return this.instance?.classes.find((c) => c.id === this.classId) ?? null;
  }

  get version() {
    return this.view?.version ?? null;
  }

  get violations(): Violation[] {
    return this.view?.violations ?? [];
  }

  get isDraft(): boolean {
    return this.version?.status === "draft";
  }

  get days() {
    return WEEKDAYS;
  }

  private lesson(id: number): Lesson | undefined {
    return this.instance?.lessons.find((l) => l.id === id);
  }

  private names(lesson: Lesson, placement: Placement) {
    const inst = this.instance!;
    return {
      subject: inst.subjects.find((s) => s.id === lesson.subject)?.name ?? "?",
      teacher: inst.teachers.find((t) => t.id === lesson.teacher)?.name ?? "?",
      room: inst.rooms.find((r) => r.id === placement.room)?.name ?? "?",
    };
  }

  /** Placements of the selected class, with their lesson. */
  get classPlacements(): { placement: Placement; lesson: Lesson }[] {
    if (!this.version || this.classId == null) return [];
    return this.version.timetable.placements.flatMap((placement) => {
      const lesson = this.lesson(placement.lesson);
      return lesson && lesson.class === this.classId ? [{ placement, lesson }] : [];
    });
  }

  /** Grid rows (one per slot) x columns (one per day). */
  get rows(): Row[] {
    const grid = this.grid;
    const starts = new Map<string, { placement: Placement; lesson: Lesson }>();
    const covered = new Set<string>();
    for (const item of this.classPlacements) {
      starts.set(slotKey(item.placement.start), item);
      for (let k = 1; k < item.lesson.duration; k++) {
        covered.add(slotKey({ day: item.placement.start.day, index: item.placement.start.index + k }));
      }
    }
    const targets = this.moveTargets;
    return grid.slot_starts.map((_, index) => ({
      time: slotStart(grid, index),
      cells: WEEKDAYS.map((day): Cell => {
        const slot = { day, index };
        const key = slotKey(slot);
        const item = starts.get(key);
        if (item) {
          const { placement, lesson } = item;
          return {
            kind: "session",
            lesson: lesson.id,
            slot,
            span: lesson.duration,
            ...this.names(lesson, placement),
            ...subjectColor(lesson.subject),
            pinned: placement.pinned,
            selected: lesson.id === this.selectedLesson,
          };
        }
        if (covered.has(key)) return { kind: "covered", slot };
        if (!isOpen(grid, slot)) return { kind: "closed", slot };
        return { kind: "free", slot, target: targets.get(key) };
      }),
    }));
  }

  get selected() {
    if (this.selectedLesson == null || !this.instance || !this.version) return null;
    const placement = this.version.timetable.placements.find((p) => p.lesson === this.selectedLesson);
    const lesson = this.lesson(this.selectedLesson);
    if (!placement || !lesson) return null;
    const room = this.instance.rooms.find((r) => r.id === placement.room);
    const size = this.instance.classes.find((c) => c.id === lesson.class)?.size ?? 0;
    return {
      lesson: lesson.id,
      ...this.names(lesson, placement),
      when: describeSlot(this.grid, placement.start, lesson.duration, this.lang),
      pinned: placement.pinned,
      capacity: room?.capacity ?? 0,
      students: size,
      capacityOk: (room?.capacity ?? 0) >= size,
    };
  }

  get indicators() {
    const v = this.version;
    return {
      hardViolations: this.violations.length,
      softPenalty: v?.soft_penalty ?? null,
      backend: v?.backend === "cpsat" ? "CP-SAT" : v?.backend === "greedy" ? this.m.week.greedy : (v?.backend ?? "—"),
      solveTime: this.busy === "solve" ? this.m.week.running : formatDuration(v?.solve_ms, this.lang),
      version: v ? this.m.week.versionState(v.label, v.status === "draft") : this.m.week.noVersion,
    };
  }

  /**
   * While moving: for each free start slot, "ok" if the move keeps the hard
   * constraints the timetable already satisfies, "conflict" otherwise.
   * Computed in the browser by the WASM validator (same code as the server).
   */
  get moveTargets(): Map<string, "ok" | "conflict"> {
    const out = new Map<string, "ok" | "conflict">();
    const validate = this.validate;
    const inst = this.instance;
    const version = this.version;
    if (!this.moving || !validate || !inst || !version || this.selectedLesson == null) return out;
    const lessonId = this.selectedLesson;
    const current = version.timetable.placements.find((p) => p.lesson === lessonId);
    if (!current) return out;
    const baseline = validate(inst, version.timetable).length;
    for (const day of WEEKDAYS) {
      for (let index = 0; index < this.grid.slot_starts.length; index++) {
        const start = { day, index };
        if (!isOpen(this.grid, start)) continue;
        const placements = version.timetable.placements.map((p) => (p.lesson === lessonId ? { ...p, start } : p));
        out.set(slotKey(start), validate(inst, { placements }).length <= baseline ? "ok" : "conflict");
      }
    }
    return out;
  }

  get solveLabel(): string {
    return this.busy === "solve" ? this.m.week.solveBusy : this.m.week.solve;
  }

  /** Download link of the CSV export for the selected class. */
  get exportUrl(): string | null {
    if (!this.version || this.classId == null) return null;
    return `/api/timetables/${this.version.id}/export.csv?class=${this.classId}`;
  }

  // ---- commands --------------------------------------------------------

  selectClass(id: number): void {
    this.classId = id;
    this.selectedLesson = null;
    this.moving = false;
  }

  selectSession(lesson: number): void {
    this.selectedLesson = this.selectedLesson === lesson && !this.moving ? null : lesson;
    this.moving = false;
  }

  setLang(lang: Lang): void {
    this.lang = lang;
  }

  /** Text in the current language. */
  get m() {
    return messages(this.lang);
  }

  dismiss(): void {
    this.error = null;
    this.notice = null;
  }

  async solve(timeLimitS = 60): Promise<void> {
    this.busy = "solve";
    this.error = null;
    this.notice = null;
    try {
      const report = unwrap(await this.api.POST("/api/timetables/generate", { body: { time_limit_s: timeLimitS } }));
      const view = unwrap(await this.api.GET("/api/timetables/latest"));
      runInAction(() => {
        this.view = view;
        this.conflict = null;
        this.selectedLesson = null;
        this.moving = false;
        this.notice = this.m.week.generated(report.label, report.placed, report.pinned_kept, !!report.stats.optimal);
      });
    } catch (e) {
      runInAction(() => (this.conflict = conflictOf(e)));
      this.fail(e);
    } finally {
      runInAction(() => (this.busy = null));
    }
  }

  async togglePin(): Promise<void> {
    const sel = this.selected;
    if (!sel) return;
    await this.edit(sel.lesson, { pinned: !sel.pinned });
  }

  startMove(): void {
    if (this.selected && this.isDraft) this.moving = true;
  }

  cancelMove(): void {
    this.moving = false;
  }

  async moveTo(slot: Slot): Promise<void> {
    if (!this.moving || this.selectedLesson == null) return;
    const lesson = this.selectedLesson;
    this.moving = false;
    await this.edit(lesson, { start: slot });
  }

  async validateVersion(): Promise<void> {
    if (!this.version) return;
    this.busy = "validate";
    this.error = null;
    try {
      const view = unwrap(
        await this.api.POST("/api/timetables/{id}/validate", { params: { path: { id: this.version.id } } }),
      );
      runInAction(() => {
        this.view = view;
        this.notice = this.m.week.validatedNotice(view.version.label);
      });
    } catch (e) {
      this.fail(e);
    } finally {
      runInAction(() => (this.busy = null));
    }
  }

  private async edit(lesson: number, body: { start?: Slot; pinned?: boolean }): Promise<void> {
    if (!this.version) return;
    this.busy = "save";
    this.error = null;
    try {
      const view = unwrap(
        await this.api.PATCH("/api/timetables/{id}/placements/{lesson}", {
          params: { path: { id: this.version.id, lesson } },
          body,
        }),
      );
      runInAction(() => (this.view = view));
    } catch (e) {
      this.fail(e);
    } finally {
      runInAction(() => (this.busy = null));
    }
  }

  private fail(e: unknown): void {
    runInAction(() => {
      this.error = e instanceof ApiError ? e.message : e instanceof Error ? e.message : String(e);
    });
  }
}

/** The infeasibility detail of a 422 from the solver, if that is what `e` is. */
export function conflictOf(e: unknown): Conflict | null {
  if (!(e instanceof ApiError) || e.status !== 422) return null;
  const d = e.body?.detail as { kind?: string; reason?: string; lessons?: number[]; constraints?: number[] } | null;
  if (d?.kind !== "infeasible") return null;
  return { reason: d.reason ?? "", lessons: d.lessons ?? [], constraints: d.constraints ?? [] };
}
