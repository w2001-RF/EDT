import { describe, expect, it } from "vitest";
import { WeekViewModel, type SessionCell } from "../src";
import { FakeServer } from "./fake-api";

async function loaded(server = new FakeServer()) {
  const vm = new WeekViewModel(server.client(), (inst, tt) => FakeServer.clashes(inst, tt.placements));
  await vm.load();
  return { vm, server };
}

describe("WeekViewModel", () => {
  it("loads without any version and selects the first class", async () => {
    const { vm } = await loaded();
    expect(vm.error).toBeNull();
    expect(vm.version).toBeNull();
    expect(vm.currentClass?.code).toBe("1AC-A");
    expect(vm.indicators.version).toBe("aucune");
  });

  it("solves, then draws the class grid with a two-hour block", async () => {
    const { vm } = await loaded();
    await vm.solve();
    expect(vm.notice).toContain("v1 générée");
    expect(vm.indicators).toMatchObject({ backend: "CP-SAT", solveTime: "38 s", version: "v1 · brouillon" });

    const monday8 = vm.rows[0]!.cells[0] as SessionCell;
    expect(monday8).toMatchObject({ kind: "session", subject: "Mathématiques", teacher: "M. Alami", room: "Salle 101" });
    const tue10 = vm.rows[2]!.cells[1] as SessionCell;
    expect(tue10).toMatchObject({ kind: "session", subject: "EPS", span: 2 });
    expect(vm.rows[3]!.cells[1]!.kind).toBe("covered");
    expect(vm.rows[4]!.cells[2]!.kind).toBe("closed"); // Wednesday afternoon
    // 1AC-B only sees its own lesson.
    vm.selectClass(2);
    expect(vm.rows.flatMap((r) => r.cells).filter((c) => c.kind === "session")).toHaveLength(1);
  });

  it("selects, pins and moves a session, previewing conflicts", async () => {
    const { vm, server } = await loaded();
    await vm.solve();
    vm.selectSession(2);
    expect(vm.selected).toMatchObject({ subject: "EPS", when: "Mardi · 10:00 – 12:00", capacityOk: true });

    await vm.togglePin();
    expect(vm.selected?.pinned).toBe(true);
    expect(server.calls).toContain("PATCH /api/timetables/1/placements/2");

    vm.startMove();
    expect(vm.moving).toBe(true);
    const monday8 = vm.rows[0]!.cells[0]!;
    expect(monday8.kind).toBe("session"); // occupied by maths
    const friday8 = vm.rows[0]!.cells[4]!;
    expect(friday8).toMatchObject({ kind: "free", target: "ok" });

    await vm.moveTo({ day: "FRI", index: 0 });
    expect(vm.moving).toBe(false);
    expect(vm.selected?.when).toBe("Vendredi · 08:00 – 10:00");
  });

  it("shows the server error when editing a validated version", async () => {
    const { vm } = await loaded();
    await vm.solve();
    await vm.validateVersion();
    expect(vm.isDraft).toBe(false);
    expect(vm.indicators.version).toBe("v1 · validée");
    vm.selectSession(1);
    await vm.togglePin();
    expect(vm.error).toContain("validated");
  });

  it("builds the CSV export link for the selected class", async () => {
    const { vm } = await loaded();
    expect(vm.exportUrl).toBeNull();
    await vm.solve();
    expect(vm.exportUrl).toBe("/api/timetables/1/export.csv?class=1");
  });
});
