// In-memory stand-in for the Rust API, enough for ViewModel tests.
import {
  createApiClient,
  type AbsenceDetail,
  type AbsenceSummary,
  type CalendarView,
  type ConstraintSpec,
  type Cover,
  type StoredConstraint,
  type Instance,
  type Placement,
  type Proposal,
  type ProposalAnswer,
  type TeacherWeek,
  type VersionView,
  type Violation,
} from "@edt/api-client";
import { DEFAULT_GRID } from "@edt/core";

export function demoInstance(): Instance {
  return {
    grid: DEFAULT_GRID,
    teachers: [
      { id: 1, name: "M. Alami", subjects: [1], max_weekly_hours: 44 },
      { id: 2, name: "M. Amrani", subjects: [2], max_weekly_hours: 44 },
    ],
    rooms: [
      { id: 1, name: "Salle 101", kind: "classroom", capacity: 36 },
      { id: 2, name: "Terrain", kind: "sports_field", capacity: 80 },
    ],
    classes: [
      { id: 1, code: "1AC-A", size: 32 },
      { id: 2, code: "1AC-B", size: 30 },
    ],
    subjects: [
      { id: 1, name: "Mathématiques", room_kind: "classroom" },
      { id: 2, name: "EPS", room_kind: "sports_field" },
    ],
    lessons: [
      { id: 1, class: 1, subject: 1, teacher: 1, duration: 1 },
      { id: 2, class: 1, subject: 2, teacher: 2, duration: 2 },
      { id: 3, class: 2, subject: 1, teacher: 1, duration: 1 },
    ],
    constraints: [],
  };
}

export class FakeServer {
  instance = demoInstance();
  view: VersionView | null = null;
  calls: string[] = [];

  /** Naive check: two placements of the same teacher or class at the same start. */
  static clashes(instance: Instance, placements: Placement[]): Violation[] {
    const out: Violation[] = [];
    placements.forEach((a, i) =>
      placements.slice(i + 1).forEach((b) => {
        const la = instance.lessons.find((l) => l.id === a.lesson)!;
        const lb = instance.lessons.find((l) => l.id === b.lesson)!;
        if (a.start.day === b.start.day && a.start.index === b.start.index && la.class === lb.class) {
          out.push({ type: "ClassClash", class: la.class, slot: a.start, lessons: [a.lesson, b.lesson] });
        }
      }),
    );
    return out;
  }

  private generate(): VersionView {
    const placements: Placement[] = [
      { lesson: 1, start: { day: "MON", index: 0 }, room: 1, pinned: false },
      { lesson: 2, start: { day: "TUE", index: 2 }, room: 2, pinned: false },
      { lesson: 3, start: { day: "MON", index: 0 }, room: 1, pinned: false },
    ];
    return {
      version: {
        id: 1,
        label: "v1",
        backend: "cpsat",
        status: "draft",
        created_at: "2026-12-02T10:00:00Z",
        solve_ms: 38000,
        soft_penalty: 12,
        timetable: { placements },
        overrides: [],
      },
      violations: [],
    };
  }

  calendar: CalendarView = {
    name: "École Plus 2026-2027",
    first_day: "2026-09-07",
    last_day: "2026-10-01",
    days: [
      { date: "2026-09-04", kind: "staggered_start", label: "Rentrée collège" },
      { date: "2026-09-06", kind: "sunday", label: null },
      { date: "2026-09-07", kind: "teaching", label: null },
      { date: "2026-09-08", kind: "teaching", label: null },
      { date: "2026-10-01", kind: "provisional_holiday", label: "Fête test" },
    ],
    provisional: ["Fête test"],
  };

  /** Short absence of M. Alami (2 sessions) and a long one of M. Amrani. */
  absences: AbsenceSummary[] = [
    {
      id: 1,
      teacher: 1,
      teacher_name: "M. Alami",
      first: "2026-09-14",
      last: "2026-09-15",
      reason: "Événement familial",
      status: "to_cover",
      version: null,
      sessions: 2,
      covered: 0,
      suggest_period: false,
    },
    {
      id: 2,
      teacher: 2,
      teacher_name: "M. Amrani",
      first: "2026-11-02",
      last: "2027-02-07",
      reason: "Congé de maternité",
      status: "to_cover",
      version: null,
      sessions: 14,
      covered: 0,
      suggest_period: true,
    },
  ];
  covers = new Map<string, Cover>();
  periodValidated = false;

  // ---- phase 5 (mobile)
  /** Covers proposed to M. Amrani (2) for M. Alami's absence. */
  proposals: Proposal[] = [
    {
      absence: 1,
      date: "2026-09-14",
      lesson: 1,
      start: { day: "MON", index: 0 },
      duration: 1,
      class: 1,
      subject: 1,
      room: 1,
      absent_teacher: "M. Alami",
      cover: { kind: "teacher", teacher: 2 },
      qualified: true,
      week_hours: 12,
      max_weekly_hours: 44,
      least_loaded: true,
      instructions: "Chapitre 3, exercices 1 à 4.",
    },
  ];
  answers: ProposalAnswer[] = [];
  /** What a refusal hands the session to. */
  nextAfterDecline: Cover = { kind: "teacher", teacher: 3 };
  /** M. Alami (1) is absent this week; requests to the teacher routes. */
  teacherQueries: string[] = [];

  /** M. Amrani's week of 14 September: a cover on Monday, EPS on Tuesday, a holiday on Saturday. */
  teacherWeek(teacher: number): TeacherWeek {
    const accepted = this.answers.some((a) => a.accept && a.lesson === 1);
    const pending = this.proposals.some((p) => p.lesson === 1 && p.cover.kind === "teacher" && p.cover.teacher === teacher);
    const day = (date: string, sessions: TeacherWeek["days"][number]["sessions"] = []) => ({
      date,
      kind: "teaching" as const,
      label: null,
      sessions,
    });
    return {
      teacher,
      name: this.instance.teachers.find((t) => t.id === teacher)!.name,
      max_weekly_hours: 44,
      week_hours: 2 + (accepted ? 1 : 0),
      days: [
        day(
          "2026-09-14",
          accepted || pending
            ? [
                {
                  lesson: 1,
                  start: { day: "MON", index: 0 },
                  duration: 1,
                  class: 1,
                  subject: 1,
                  room: 1,
                  absent: false,
                  covering: { absence: 1, absent_teacher: "M. Alami", study: false, status: accepted ? "accepted" : "proposed" },
                },
              ]
            : [],
        ),
        day("2026-09-15", [
          { lesson: 2, start: { day: "TUE", index: 2 }, duration: 2, class: 1, subject: 2, room: 2, absent: false, covering: null },
        ]),
        day("2026-09-16"),
        day("2026-09-17"),
        day("2026-09-18"),
        { date: "2026-09-19", kind: "public_holiday", label: "Fête test", sessions: [] },
      ],
    };
  }

  // ---- phase 3
  constraints: StoredConstraint[] = [];
  /** `ai-service` configured; false answers 503 on /api/assistant/*. */
  assistant = true;
  /** Generation fails with this conflict when set. */
  infeasible: { reason: string; lessons: number[]; constraints: number[] } | null = null;
  /** Bodies posted to the assistant, to check what is sent. */
  assistantBodies: unknown[] = [];

  /** What the fake "AI" understands: Amrani on Wednesday afternoon, or nothing. */
  static proposal(text: string) {
    if (/amrani/i.test(text)) {
      const constraint: ConstraintSpec = {
        type: "TeacherUnavailable",
        teacher: 2,
        day: "WED",
        half_day: "afternoon",
        strength: { kind: "hard" },
      };
      return {
        constraint,
        explanation: "M. Amrani ne peut pas enseigner le mercredi après-midi.",
        description: "M. Amrani n'enseigne pas le mercredi après-midi (obligatoire)",
        problems: [],
      };
    }
    if (/inconnu/i.test(text)) {
      return {
        constraint: { type: "TeacherMaxGaps", teacher: 42, max_per_week: 2, strength: { kind: "soft", weight: 5 } },
        explanation: "Compris.",
        description: null,
        problems: ["enseignant inconnu teacher#42"],
      };
    }
    return { constraint: null, explanation: "Quel jour ? Précisez la demi-journée.", description: null, problems: [] };
  }

  private detail(id: number): AbsenceDetail {
    const summary = { ...this.absences.find((a) => a.id === id)! };
    if (summary.status === "period_created") {
      return {
        summary,
        sessions: [],
        period: {
          version: {
            id: 2,
            label: "v2",
            backend: "cpsat",
            status: this.periodValidated ? "validated" : "draft",
            created_at: "2026-12-03T10:00:00Z",
            solve_ms: 1200,
            soft_penalty: 0,
            parent: 1,
            period: { first: summary.first, last: summary.last },
          },
          substitute: 3,
          strategy: "moved_absent_lessons",
          stats: null,
          diff: {
            moved: 1,
            teacher_changed: 1,
            added: 0,
            removed: 0,
            unchanged: 2,
            changes: [
              {
                lesson: 2,
                before: { start: { day: "TUE", index: 2 }, room: 2, teacher: 2 },
                after: { start: { day: "WED", index: 0 }, room: 2, teacher: 3 },
              },
            ],
          },
        },
      };
    }
    const sessions = [
      { date: "2026-09-14", lesson: 1, start: { day: "MON" as const, index: 0 }, duration: 1, class: 1, subject: 1 },
      { date: "2026-09-15", lesson: 3, start: { day: "TUE" as const, index: 1 }, duration: 1, class: 2, subject: 1 },
    ].map((s) => ({
      ...s,
      cover: this.covers.get(`${s.date}-${s.lesson}`) ?? null,
      options: [
        { cover: { kind: "teacher" as const, teacher: 2 }, qualified: true, week_hours: 12, max_weekly_hours: 44 },
        { cover: { kind: "study" as const, supervisor: 2 }, qualified: false, week_hours: 12, max_weekly_hours: 44 },
      ],
    }));
    summary.covered = sessions.filter((s) => s.cover).length;
    summary.status = summary.covered === summary.sessions ? "covered" : "to_cover";
    return { summary, sessions, period: null };
  }

  fetch = async (input: Request | string | URL, init?: RequestInit): Promise<Response> => {
    const req = input instanceof Request ? input : new Request(input, init);
    const url = new URL(req.url);
    const key = `${req.method} ${url.pathname}`;
    this.calls.push(key);
    const json = (body: unknown, status = 200) =>
      new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } });

    if (key === "GET /api/instance") return json(this.instance);
    if (key === "GET /api/timetables/latest")
      return this.view ? json(this.view) : json({ error: "no timetable version yet" }, 404);
    if (key === "POST /api/timetables/generate") {
      if (this.infeasible)
        return json({ error: `infeasible: ${this.infeasible.reason}`, detail: { kind: "infeasible", ...this.infeasible } }, 422);
      this.view = this.generate();
      return json({
        version: 1,
        label: "v1",
        placed: 3,
        pinned_kept: 0,
        violations: [],
        stats: { backend: "cpsat", elapsed_ms: 38000, soft_penalty: 12, optimal: true },
      });
    }
    const patch = url.pathname.match(/^\/api\/timetables\/(\d+)\/placements\/(\d+)$/);
    if (req.method === "PATCH" && patch && this.view) {
      if (this.view.version.status !== "draft") return json({ error: "conflict: v1 is validated" }, 409);
      const edit = (await req.json()) as { start?: Placement["start"]; pinned?: boolean };
      const lesson = Number(patch[2]);
      const placements = this.view.version.timetable.placements.map((p) =>
        p.lesson === lesson ? { ...p, start: edit.start ?? p.start, pinned: edit.pinned ?? p.pinned } : p,
      );
      this.view = {
        version: { ...this.view.version, timetable: { placements } },
        violations: FakeServer.clashes(this.instance, placements),
      };
      return json(this.view);
    }
    if (key === "POST /api/timetables/2/validate") {
      this.periodValidated = true;
      return json({ version: { ...this.view?.version, id: 2 }, violations: [] });
    }
    if (req.method === "POST" && /\/validate$/.test(url.pathname) && this.view) {
      this.view = { ...this.view, version: { ...this.view.version, status: "validated" } };
      return json(this.view);
    }
    if (key === "GET /api/calendar") return json(this.calendar);
    if (key === "POST /api/calendar/exceptional-days") {
      const body = (await req.json()) as { date: string; label: string };
      if (body.date > this.calendar.last_day) return json({ error: "bad request: outside the school year" }, 400);
      this.calendar = {
        ...this.calendar,
        days: this.calendar.days.map((d) => (d.date === body.date ? { ...d, kind: "exceptional", label: body.label } : d)),
      };
      return json(this.calendar);
    }
    if (key === "POST /api/calendar/holidays/confirm") {
      const body = (await req.json()) as { label: string; shift_days: number };
      this.calendar = {
        ...this.calendar,
        provisional: this.calendar.provisional.filter((p) => p !== body.label),
        days: this.calendar.days.map((d) => (d.label === body.label ? { ...d, kind: "public_holiday" } : d)),
      };
      return json(this.calendar);
    }
    if (key === "GET /api/calendar/annual") {
      const exceptional = this.calendar.days.some((d) => d.kind === "exceptional") ? 60 : 0;
      return json({
        version: 1,
        period_versions: this.periodValidated ? [2] : [],
        teaching_days: 2,
        sessions: 3,
        lines: [
          {
            class: 1,
            subject: 1,
            target_minutes: 10200,
            nominal_minutes: 10200,
            planned_minutes: 9000 - exceptional,
            lost_holidays: 600,
            lost_provisional: 0,
            lost_exceptional: exceptional,
            lost_ramadan: 600,
            lost_absences: 0,
          },
          {
            class: 2,
            subject: 1,
            target_minutes: 3000,
            nominal_minutes: 3000,
            planned_minutes: 3000,
            lost_holidays: 0,
            lost_provisional: 0,
            lost_exceptional: 0,
            lost_ramadan: 0,
            lost_absences: 0,
          },
        ],
      });
    }
    if (url.pathname.startsWith("/api/assistant/") || /^\/api\/absences\/\d+\/advice$/.test(url.pathname)) {
      if (!this.assistant) return json({ error: "assistant IA non configuré (ai_service_url)" }, 503);
      const body = await req.json().catch(() => null);
      this.assistantBodies.push(body);
      if (key === "POST /api/assistant/propose-constraint") return json(FakeServer.proposal((body as { text: string }).text));
      if (key === "POST /api/assistant/explain-conflict")
        return json({
          text: "Le labo de physique n'a que 30 heures libres pour 34 heures demandées.",
          suggestions: ["Dédoubler un groupe de 2AC", "Ajouter un créneau de labo le samedi matin"],
        });
      if (key === "POST /api/assistant/what-if")
        return json({ summary: "Faisable : une séance de M. Amrani passe au jeudi.", result: this.whatIf() });
      if (url.pathname.endsWith("/advice"))
        return json({
          summary: "Confier les deux séances à M. Amrani, le moins chargé cette semaine.",
          notifications: [{ teacher: 2, message: "Bonjour, pourriez-vous assurer la séance de lundi 8 h en 1AC-A ?" }],
        });
    }
    const teacher = url.pathname.match(/^\/api\/teachers\/(\d+)\/(week|proposals|proposals\/answer)$/);
    if (teacher) {
      const id = Number(teacher[1]);
      this.teacherQueries.push(`${req.method} ${teacher[2]}${url.search}`);
      if (!this.instance.teachers.some((t) => t.id === id)) return json({ error: "entity not found: teacher" }, 404);
      if (teacher[2] === "week") return json(this.teacherWeek(id));
      if (teacher[2] === "proposals") {
        const from = url.searchParams.get("from") ?? "";
        return json(this.proposals.filter((p) => p.cover.kind === "teacher" && p.cover.teacher === id && p.date >= from));
      }
      const body = (await req.json()) as ProposalAnswer;
      const p = this.proposals.find((x) => x.absence === body.absence && x.date === body.date && x.lesson === body.lesson);
      if (!p || p.cover.kind !== "teacher" || p.cover.teacher !== id)
        return json({ error: "conflict: this session is no longer proposed to you" }, 409);
      this.answers.push(body);
      this.proposals = this.proposals.filter((x) => x !== p);
      return json(body.accept ? { accepted: true, next: null } : { accepted: false, next: this.nextAfterDecline });
    }
    if (key === "POST /api/what-if") return json(this.whatIf());
    if (key === "GET /api/constraints") return json(this.constraints);
    if (key === "POST /api/constraints") {
      const body = (await req.json()) as Omit<StoredConstraint, "id">;
      const stored = { id: this.constraints.length + 1, ...body };
      this.constraints.push(stored);
      return json(stored);
    }
    const constraint = url.pathname.match(/^\/api\/constraints\/(\d+)$/);
    if (req.method === "DELETE" && constraint) {
      const before = this.constraints.length;
      this.constraints = this.constraints.filter((c) => c.id !== Number(constraint[1]));
      return before === this.constraints.length
        ? json({ error: "not found: constraint" }, 404)
        : new Response(null, { status: 204 });
    }
    if (key === "GET /api/absences") return json(this.absences.map((a) => this.detail(a.id).summary));
    if (key === "POST /api/absences") {
      const body = (await req.json()) as {
        teacher: number;
        first: string;
        last: string;
        reason: string | null;
        instructions?: string | null;
      };
      if (body.last < body.first) return json({ error: "bad request: the absence ends before it starts" }, 400);
      const id = this.absences.length + 1;
      this.absences.unshift({
        id,
        ...body,
        teacher_name: this.instance.teachers.find((t) => t.id === body.teacher)!.name,
        status: "to_cover",
        version: null,
        sessions: 2,
        covered: 0,
        suggest_period: false,
      });
      return json(this.detail(id));
    }
    const absence = url.pathname.match(/^\/api\/absences\/(\d+)(\/[a-z-]+)?$/);
    if (absence) {
      const id = Number(absence[1]);
      const action = `${req.method} ${absence[2] ?? ""}`;
      if (action === "GET ") return json(this.detail(id));
      if (action === "PUT /covers") {
        const body = (await req.json()) as { date: string; lesson: number; cover: Cover };
        this.covers.set(`${body.date}-${body.lesson}`, body.cover);
        return json(this.detail(id));
      }
      if (action === "POST /auto-cover") {
        for (const s of this.detail(id).sessions) if (!s.cover) this.covers.set(`${s.date}-${s.lesson}`, s.options[0]!.cover);
        return json(this.detail(id));
      }
      if (action === "POST /period") {
        const a = this.absences.find((x) => x.id === id)!;
        a.status = "period_created";
        a.version = 2;
        return json(this.detail(id));
      }
    }
    if (key === "GET /api/timetables")
      return json([
        {
          id: 2,
          label: "v2",
          backend: "cpsat",
          status: "draft",
          created_at: "2026-12-03T10:00:00Z",
          solve_ms: 1200,
          soft_penalty: 0,
          parent: 1,
          period: { first: "2026-11-02", last: "2027-02-07" },
        },
        {
          id: 1,
          label: "v1",
          backend: "cpsat",
          status: "validated",
          created_at: "2026-12-02T10:00:00Z",
          solve_ms: 38000,
          soft_penalty: 12,
          parent: null,
          period: null,
        },
      ]);
    if (key === "GET /api/timetables/1/diff") return json({ error: "bad request: v1 has no earlier version" }, 400);
    if (key === "GET /api/timetables/2/diff") {
      this.absences[1]!.status = "period_created";
      const plan = this.detail(2).period!;
      return json({
        from: { ...plan.version, id: 1, label: "v1", parent: null, period: null },
        to: plan.version,
        diff: plan.diff,
      });
    }
    return json({ error: `unhandled ${key}` }, 500);
  };

  private whatIf() {
    return {
      feasible: true,
      constraints: [],
      stats: { backend: "cpsat", elapsed_ms: 900, soft_penalty: 0, optimal: true },
      diff: { moved: 1, teacher_changed: 0, added: 0, removed: 0, unchanged: 2, changes: [] },
      timetable: { placements: [] },
      conflict: null,
    };
  }

  client() {
    return createApiClient("http://edt.test", this.fetch);
  }
}
