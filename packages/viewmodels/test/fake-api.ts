// In-memory stand-in for the Rust API, enough for ViewModel tests.
import { createApiClient, type Instance, type Placement, type VersionView, type Violation } from "@edt/api-client";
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
      },
      violations: [],
    };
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
    if (req.method === "POST" && /\/validate$/.test(url.pathname) && this.view) {
      this.view = { ...this.view, version: { ...this.view.version, status: "validated" } };
      return json(this.view);
    }
    if (key === "GET /api/calendar")
      return json({
        name: "École Plus 2026-2027",
        first_day: "2026-09-07",
        last_day: "2026-10-01",
        days: [
          { date: "2026-09-04", kind: "staggered_start", label: "Rentrée collège" },
          { date: "2026-09-06", kind: "sunday", label: null },
          { date: "2026-09-07", kind: "teaching", label: null },
          { date: "2026-10-01", kind: "provisional_holiday", label: "Fête test" },
        ],
      });
    if (key === "GET /api/calendar/annual")
      return json({
        version: 1,
        teaching_days: 1,
        sessions: 3,
        deficits: [],
        volumes: [{ class: 1, subject: 1, planned_minutes: 9000 }],
      });
    return json({ error: `unhandled ${key}` }, 500);
  };

  client() {
    return createApiClient("http://edt.test", this.fetch);
  }
}
