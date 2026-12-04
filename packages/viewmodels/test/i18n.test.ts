import { describe, expect, it } from "vitest";
import { MESSAGES, formatDate, formatGap, formatSpan, monthLabel } from "@edt/core";
import { AbsencesViewModel, AssistantViewModel, ShellViewModel, VersionsViewModel, describeConstraint } from "../src";
import { FakeServer, demoInstance } from "./fake-api";

/** Every leaf of a message tree, with its path. */
function leaves(value: unknown, path = ""): [string, unknown][] {
  if (value && typeof value === "object" && !Array.isArray(value)) {
    return Object.entries(value).flatMap(([k, v]) => leaves(v, path ? `${path}.${k}` : k));
  }
  return [[path, value]];
}

describe("messages", () => {
  it("Arabic has every French entry, translated", () => {
    const fr = new Map(leaves(MESSAGES.fr));
    const ar = new Map(leaves(MESSAGES.ar));
    expect([...ar.keys()].sort()).toEqual([...fr.keys()].sort());
    const same = [...fr].filter(([k, v]) => typeof v === "string" && v === ar.get(k)).map(([k]) => k);
    expect(same).toEqual([]);
    for (const [k, v] of ar) {
      if (typeof v === "string") expect(v, k).not.toBe("");
      if (Array.isArray(v)) expect((v as unknown[]).length, k).toBe((fr.get(k) as unknown[]).length);
    }
  });

  it("formats dates, spans and hours in Arabic", () => {
    expect(formatDate("2026-09-14", true, "ar")).toBe("الإثنين 14 شتنبر 2026");
    expect(monthLabel(2026, 7, "ar")).toBe("غشت 2026");
    expect(formatSpan("2026-09-14", "2026-09-14", "ar")).toBe("يوم واحد");
    expect(formatSpan("2026-09-14", "2026-09-15", "ar")).toBe("يومان");
    expect(formatSpan("2026-09-14", "2026-09-18", "ar")).toBe("5 أيام");
    expect(formatSpan("2026-09-14", "2026-12-20", "ar")).toBe("14 أسبوعا");
    expect(formatGap(-180, "ar")).toBe("⁦+3⁩ س");
    expect(formatGap(720)).toBe("−12 h");
    expect(formatSpan("2026-09-14", "2026-09-15")).toBe("2 jours");
  });
});

describe("language of the view models", () => {
  it("shell: menu, title and reading direction follow the language", () => {
    const shell = new ShellViewModel("versions", "ar");
    expect(shell.lang).toBe("ar");
    expect(shell.dir).toBe("rtl");
    expect(shell.title).toBe("النسخ");
    expect(shell.nav[1]).toEqual({ route: "week", label: "الأسبوع النموذجي", ready: true });
    shell.setLang("fr");
    expect([shell.dir, shell.title]).toEqual(["ltr", "Versions"]);
    expect(new ShellViewModel("week", "en").lang).toBe("fr");
  });

  it("absences: cards and options switch language without reloading", async () => {
    const vm = new AbsencesViewModel(new FakeServer().client());
    await vm.load();
    vm.setLang("ar");
    expect(vm.cards[0]!.status.label).toBe("للتعويض");
    expect(vm.cards[0]!.detail).toBe("Événement familial · يومان");
    expect(vm.cards[1]!.detail).toContain("14 أسبوعا");
    expect(vm.sessionRows[0]!.when).toBe("الإثنين 14 شتنبر · 08:00 – 09:00");
    expect(vm.sessionRows[0]!.options[1]!.label).toBe("دراسة مراقبة (M. Amrani)");
    vm.setLang("fr");
    expect(vm.cards[0]!.status.label).toBe("À couvrir");
  });

  it("assistant: constraints described and the language sent to the assistant", async () => {
    const server = new FakeServer();
    const vm = new AssistantViewModel(server.client());
    vm.setLang("ar");
    const spec = {
      type: "TeacherUnavailable" as const,
      teacher: demoInstance().teachers[0]!.id,
      day: "WED" as const,
      half_day: "afternoon" as const,
      strength: { kind: "hard" as const },
    };
    const name = demoInstance().teachers[0]!.name;
    expect(describeConstraint(demoInstance(), spec, "ar")).toBe(`${name} لا يدرّس يوم الأربعاء بعد الزوال (إلزامي)`);
    expect(describeConstraint(demoInstance(), spec)).toBe(`${name} n'enseigne pas le mercredi après-midi (obligatoire)`);

    await vm.propose();
    expect(vm.error).toContain("اكتب القيد");
    vm.setText("السيدة بناني لا يمكنها التدريس يوم الأربعاء بعد الزوال");
    await vm.propose();
    expect(server.assistantBodies.at(-1)).toMatchObject({ lang: "ar" });
  });

  it("versions: first version note in the current language", async () => {
    const vm = new VersionsViewModel(new FakeServer().client());
    vm.setLang("ar");
    await vm.load();
    if (vm.diffNote) expect(vm.diffNote).toBe("النسخة الأولى: لا شيء للمقارنة.");
    expect(vm.rows.every((r) => r.status === "مسودة" || r.status === "معتمدة")).toBe(true);
  });
});
