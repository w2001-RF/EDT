import { describe, expect, it } from "vitest";
import { AbsencesViewModel, AssistantViewModel, WeekViewModel, describeConstraint } from "../src";
import { FakeServer, demoInstance } from "./fake-api";

describe("AssistantViewModel", () => {
  it("proposes a constraint, then records it with its sentence on Confirmer", async () => {
    const server = new FakeServer();
    const vm = new AssistantViewModel(server.client());
    await vm.load();

    await vm.propose();
    expect(vm.error).toContain("Écrivez la contrainte");

    vm.setText("M. Amrani ne peut pas le mercredi après-midi");
    await vm.propose();
    expect(vm.error).toBeNull();
    expect(vm.canConfirm).toBe(true);
    expect(vm.proposal?.description).toBe("M. Amrani n'enseigne pas le mercredi après-midi (obligatoire)");
    expect(vm.proposalCode).toBe("TeacherUnavailable { M. Amrani, WED, après-midi, dure }");

    await vm.confirm();
    expect(vm.proposal).toBeNull();
    expect(vm.text).toBe("");
    expect(server.constraints).toEqual([
      expect.objectContaining({ from_ai: true, source_text: "M. Amrani ne peut pas le mercredi après-midi" }),
    ]);
    expect(vm.rows.map((r) => [r.text, r.fromAi])).toEqual([
      ["M. Amrani n'enseigne pas le mercredi après-midi (obligatoire)", true],
    ]);
    expect(vm.notice).toContain("Relancez la résolution");
  });

  it("cannot confirm an unclear sentence or a proposal with problems; Rejeter clears it", async () => {
    const vm = new AssistantViewModel(new FakeServer().client());
    vm.setText("pas de cours un jour");
    await vm.propose();
    expect(vm.proposal?.constraint).toBeNull();
    expect(vm.proposal?.explanation).toContain("Quel jour");
    expect(vm.canConfirm).toBe(false);

    vm.setText("un enseignant inconnu");
    await vm.propose();
    expect(vm.proposal?.problems).toEqual(["enseignant inconnu teacher#42"]);
    expect(vm.canConfirm).toBe(false);
    await vm.confirm();
    expect(vm.proposal).not.toBeNull();
    vm.reject();
    expect(vm.proposal).toBeNull();
  });

  it("tries a proposal with the assistant, or with the engine alone when the assistant is off", async () => {
    const server = new FakeServer();
    const vm = new AssistantViewModel(server.client());
    await vm.load();
    vm.setText("Amrani mercredi après-midi");
    await vm.propose();
    await vm.tryProposal();
    expect(vm.scenario).toEqual({
      title: "Si l'on ajoute : M. Amrani n'enseigne pas le mercredi après-midi (obligatoire)",
      feasible: true,
      summary: "Faisable : une séance de M. Amrani passe au jeudi.",
      figures: "1 séance déplacée · 0 changement d'enseignant · 2 inchangées",
    });
    expect(server.assistantBodies.at(-1)).toMatchObject({ add: [{ type: "TeacherUnavailable" }], lang: "fr" });

    server.assistant = false;
    await vm.tryProposal();
    expect(vm.error).toBeNull();
    expect(vm.scenario?.summary).toBe("1 séance déplacée · 0 changement d'enseignant · 2 inchangées");
    expect(server.calls.at(-1)).toBe("POST /api/what-if");
  });

  it("deletes a constraint and tests the timetable without one", async () => {
    const server = new FakeServer();
    server.constraints = [
      { id: 1, spec: { type: "SubjectInMorning", subject: 2, strength: { kind: "soft", weight: 3 } }, from_ai: false },
    ];
    const vm = new AssistantViewModel(server.client());
    await vm.load();
    expect(vm.rows[0]!.text).toBe("EPS le matin (souhait, poids 3)");
    await vm.tryWithout(1);
    expect(vm.scenario?.title).toBe("Sans : EPS le matin (souhait, poids 3)");
    expect(server.assistantBodies.at(-1)).toMatchObject({ remove: [1] });
    await vm.remove(1);
    expect(vm.rows).toEqual([]);
    expect(server.constraints).toEqual([]);
  });

  it("explains the conflict of a failed generation", async () => {
    const server = new FakeServer();
    server.infeasible = { reason: "2 lesson(s) could not be placed", lessons: [1, 3], constraints: [0] };
    const week = new WeekViewModel(server.client());
    await week.load();
    await week.solve();
    expect(week.error).toContain("infeasible");
    expect(week.conflict).toEqual({ reason: "2 lesson(s) could not be placed", lessons: [1, 3], constraints: [0] });

    const vm = new AssistantViewModel(server.client());
    await vm.explain(week.conflict!);
    expect(vm.explanation?.suggestions).toHaveLength(2);
    expect(server.assistantBodies.at(-1)).toMatchObject({ conflict: { lessons: [1, 3] } });

    server.infeasible = null;
    await week.solve();
    expect(week.conflict).toBeNull();
  });

  it("says when the assistant is not configured", async () => {
    const server = new FakeServer();
    server.assistant = false;
    const vm = new AssistantViewModel(server.client());
    vm.setText("Amrani");
    await vm.propose();
    expect(vm.error).toBe("Assistant IA indisponible : assistant IA non configuré (ai_service_url)");
  });

  it("describes every kind of constraint", () => {
    const i = demoInstance();
    expect(
      describeConstraint(i, { type: "MaxDailyHours", class: 1, subject: 1, max: 2, strength: { kind: "hard" } }),
    ).toBe("1AC-A : au plus 2 h de Mathématiques par jour (obligatoire)");
    expect(
      describeConstraint(i, { type: "TeacherMaxGaps", teacher: 1, max_per_week: 3, strength: { kind: "soft", weight: 5 } }),
    ).toBe("M. Alami : au plus 3 heure(s) creuse(s) par semaine (souhait, poids 5)");
    expect(
      describeConstraint(i, { type: "TeacherUnavailable", teacher: 1, day: "SAT", half_day: null, strength: { kind: "hard" } }),
    ).toBe("M. Alami n'enseigne pas le samedi (obligatoire)");
  });
});

describe("AbsencesViewModel advice", () => {
  it("asks the assistant for a recommendation without sending the reason", async () => {
    const server = new FakeServer();
    const vm = new AbsencesViewModel(server.client());
    await vm.load();
    await vm.askAdvice("ar");
    expect(vm.advice?.summary).toContain("M. Amrani");
    expect(vm.notifications).toEqual([
      { teacher: "M. Amrani", message: "Bonjour, pourriez-vous assurer la séance de lundi 8 h en 1AC-A ?" },
    ]);
    expect(server.calls.at(-1)).toBe("POST /api/absences/1/advice");
    expect(JSON.stringify(server.assistantBodies)).not.toContain("familial");

    await vm.select(2);
    expect(vm.advice).toBeNull();
  });
});
