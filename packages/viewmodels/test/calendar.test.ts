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
    expect(vm.teachingDays).toBe(2);
    expect(vm.provisional).toEqual([{ label: "Fête test", dates: "2026-10-01" }]);
    expect(vm.legend.map((l) => l.kind)).toContain("provisional_holiday");
    expect(vm.volumes).toEqual([
      {
        subject: "Mathématiques",
        target: "170 h",
        planned: "150 h",
        gap: "−20 h",
        short: true,
        causes: "Fériés 10 h · Grille Ramadan 10 h",
      },
    ]);
    vm.selectClass(2);
    expect(vm.volumes[0]).toMatchObject({ gap: "0 h", short: false, causes: "" });
  });

  it("adds an exceptional day and confirms a holiday, then reloads the volumes", async () => {
    const vm = new CalendarViewModel(new FakeServer().client());
    await vm.load();
    expect(await vm.addExceptionalDay("2026-09-08", "Journée pédagogique")).toBe(true);
    expect(vm.teachingDays).toBe(1);
    expect(vm.notice).toContain("Journée pédagogique");
    expect(vm.volumes[0]!.causes).toContain("Jours exceptionnels 1 h");

    expect(await vm.addExceptionalDay("2027-08-01", "Été")).toBe(false);
    expect(vm.error).toContain("outside the school year");

    expect(await vm.confirmHoliday("Fête test", 1)).toBe(true);
    expect(vm.provisional).toEqual([]);
    expect(vm.legend.map((l) => l.kind)).toContain("public_holiday");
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
