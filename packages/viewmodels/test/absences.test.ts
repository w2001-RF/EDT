import { describe, expect, it } from "vitest";
import { AbsencesViewModel, DIFF_PREVIEW, VersionsViewModel } from "../src";
import { FakeServer } from "./fake-api";

describe("AbsencesViewModel", () => {
  it("lists absences and selects the first one", async () => {
    const vm = new AbsencesViewModel(new FakeServer().client());
    await vm.load();
    expect(vm.error).toBeNull();
    expect(vm.cards.map((c) => [c.teacher, c.status.label, c.selected])).toEqual([
      ["M. Alami", "À couvrir", true],
      ["M. Amrani", "À couvrir", false],
    ]);
    expect(vm.cards[0]!.detail).toBe("Événement familial · 2 jours");
    expect(vm.cards[1]!.detail).toBe("Congé de maternité · 14 semaines");
    expect(vm.isLong).toBe(false);
    expect(vm.uncovered).toBe(2);
    const row = vm.sessionRows[0]!;
    expect(row.when).toBe("Lun. 14 sept. · 08:00 – 09:00");
    expect(row.what).toBe("1AC-A · Mathématiques");
    expect(row.options.map((o) => o.label)).toEqual(["M. Amrani", "Étude surveillée (M. Amrani)"]);
    expect(row.options[0]!.detail).toContain("12 h / 44 h");
  });

  it("assigns one session, then covers the rest automatically", async () => {
    const vm = new AbsencesViewModel(new FakeServer().client());
    await vm.load();
    const row = vm.sessionRows[0]!;
    await vm.assign(row.session, row.options[1]!.option.cover);
    expect(vm.sessionRows[0]!.cover).toBe("Étude surveillée (M. Amrani)");
    expect(vm.sessionRows[0]!.options[1]!.assigned).toBe(true);
    expect(vm.cards[0]!.progress).toBe("1 / 2 séance(s) couverte(s)");
    expect(vm.notice).toContain("Affecté");

    await vm.autoCover();
    expect(vm.uncovered).toBe(0);
    expect(vm.cards[0]!.status.label).toBe("Couverte");
  });

  it("turns a long absence into a period version, shows the diff and validates it", async () => {
    const vm = new AbsencesViewModel(new FakeServer().client());
    await vm.load();
    await vm.select(2);
    expect(vm.isLong).toBe(true);
    expect(vm.substituteName).toBe("Vacataire (M. Amrani)");

    vm.setSubstituteName("  ");
    await vm.planPeriod();
    expect(vm.error).toBe("Indiquez le nom du vacataire.");

    vm.setSubstituteName("Mme Vacataire");
    await vm.planPeriod();
    expect(vm.error).toBeNull();
    expect(vm.cards[1]!.status.label).toBe("Période créée");
    expect(vm.periodSummary).toBe("1 séance déplacée · 1 changement d'enseignant · 2 inchangées");
    expect(vm.diffPreview.map((l) => l.kind)).toEqual(["removed", "added"]);
    expect(vm.diffPreview[0]!.text).toBe("1AC-A · EPS · Mardi 10:00 · Terrain · M. Amrani");
    expect(vm.periodDates).toBe("Lun. 2 nov. 2026 au Dim. 7 févr. 2027");
    expect(vm.allDiffLines.length).toBeLessThanOrEqual(DIFF_PREVIEW);

    expect(vm.periodValidated).toBe(false);
    await vm.validatePeriod();
    expect(vm.periodValidated).toBe(true);
    expect(vm.notice).toContain("v2 validée");
  });

  it("declares an absence and reports API errors", async () => {
    const vm = new AbsencesViewModel(new FakeServer().client());
    await vm.load();
    expect(await vm.declare({ teacher: 2, first: "2026-10-10", last: "2026-10-01", reason: null })).toBe(false);
    expect(vm.error).toContain("ends before it starts");
    expect(await vm.declare({ teacher: 2, first: "2026-10-05", last: "2026-10-06", reason: "Formation" })).toBe(true);
    expect(vm.cards[0]!.teacher).toBe("M. Amrani");
    expect(vm.cards[0]!.selected).toBe(true);
  });
});

describe("VersionsViewModel", () => {
  it("lists versions with their scope and shows the diff of the selected one", async () => {
    const vm = new VersionsViewModel(new FakeServer().client());
    await vm.load();
    expect(vm.rows.map((r) => [r.label, r.status, r.scope])).toEqual([
      ["v2", "Brouillon", "Période du Lun. 2 nov. 2026 au Dim. 7 févr. 2027"],
      ["v1", "Validée", "Semaine de base"],
    ]);
    expect(vm.rows[0]!.origin).toBe("cpsat · 1 s · depuis v1");
    expect(vm.summary).toContain("1 séance déplacée");
    expect(vm.lines).toHaveLength(2);

    await vm.select(1);
    expect(vm.diff).toBeNull();
    expect(vm.diffNote).toBe("Première version : rien à comparer.");
  });
});
