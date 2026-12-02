import { describe, expect, it } from "vitest";
import { CalendarViewModel, ShellViewModel } from "../src";
import { FakeServer } from "./fake-api";

describe("CalendarViewModel", () => {
  it("groups days by month and lists provisional holidays and volumes", async () => {
    const vm = new CalendarViewModel(new FakeServer().client());
    await vm.load();
    expect(vm.error).toBeNull();
    expect(vm.months.map((m) => m.label)).toEqual(["Sept. 2026", "Oct. 2026"]);
    expect(vm.months[0]!.days[0]!.tip).toBe("4 Sept. 2026 · Rentrée collège");
    expect(vm.teachingDays).toBe(1);
    expect(vm.provisional).toEqual([{ label: "Fête test", dates: "2026-10-01" }]);
    expect(vm.legend.map((l) => l.kind)).toContain("provisional_holiday");
    expect(vm.volumes).toEqual([{ subject: "Mathématiques", planned: "150 h" }]);
  });
});

describe("ShellViewModel", () => {
  it("navigates and ignores unknown initial routes", () => {
    expect(new ShellViewModel("nope").route).toBe("week");
    const shell = new ShellViewModel("calendar");
    expect(shell.title).toBe("Calendrier annuel");
    shell.navigate("absences");
    expect(shell.route).toBe("absences");
  });
});
