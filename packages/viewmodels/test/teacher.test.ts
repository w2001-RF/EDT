import { describe, expect, it } from "vitest";
import {
  AbsenceRequestViewModel,
  ProfileViewModel,
  ProposalViewModel,
  TeacherViewModel,
  isIsoDate,
  longDate,
  newProposals,
  proposalKey,
  todayIso,
} from "../src";
import { FakeServer } from "./fake-api";

describe("date helpers", () => {
  it("formats and checks dates", () => {
    expect(todayIso(new Date(2026, 8, 4))).toBe("2026-09-04");
    expect(longDate("2026-09-14")).toBe("Lundi 14 septembre");
    expect(longDate("2026-09-13")).toBe("Dimanche 13 septembre");
    expect(longDate("2026-09-14", "ar")).toBe("الإثنين 14 شتنبر");
    expect(isIsoDate("2026-09-14")).toBe(true);
    expect(isIsoDate("2026-02-30")).toBe(false);
    expect(isIsoDate("14/09/2026")).toBe(false);
  });
});

describe("TeacherViewModel", () => {
  it("shows the day, the pending cover and the week load", async () => {
    const server = new FakeServer();
    const vm = new TeacherViewModel(server.client(), 2, "2026-09-14");
    await vm.load();
    expect(vm.error).toBeNull();
    expect(server.teacherQueries).toEqual(["GET week?date=2026-09-14", "GET proposals?from=2026-09-14"]);
    expect(vm.greeting).toBe("Bonjour M. Amrani");
    expect(vm.dateTitle).toBe("Lundi 14 septembre");
    // The Monday cover still waits for an answer: not counted yet.
    expect(vm.sessionCount).toBe("Aucune séance aujourd'hui");
    expect(vm.weekLoad).toBe("2 h / 44 h");
    expect(vm.weekRatio).toBeCloseTo(2 / 44);

    const card = vm.proposalCard!;
    expect(card.what).toBe("Mathématiques · 1AC-A");
    expect(card.when).toBe("Lundi 14 septembre · 08:00 – 09:00");
    expect(card.room).toBe("Salle 101");
    expect(card.replacing).toBe("Remplace M. Alami");
    expect(card.more).toBeNull();

    const row = vm.today!.rows[0]!;
    expect(row).toMatchObject({ time: "08:00 – 09:00", subject: "Mathématiques", place: "1AC-A · Salle 101" });
    expect(row.tone).toBe("pending");
    expect(row.note).toBe("En attente de votre réponse");

    // Week tab: six days, a holiday named on Saturday.
    expect(vm.days.map((d) => d.title)).toEqual([
      "Lundi 14 septembre",
      "Mardi 15 septembre",
      "Mercredi 16 septembre",
      "Jeudi 17 septembre",
      "Vendredi 18 septembre",
      "Samedi 19 septembre",
    ]);
    expect(vm.days[1]!.rows[0]).toMatchObject({ subject: "EPS", time: "10:00 – 12:00", tone: "normal" });
    expect(vm.days[2]!.off).toBeNull();
    expect(vm.days[5]!.off).toBe("Fête test");
    expect(vm.days[0]!.isToday).toBe(true);

    // Notification text of a new proposal.
    expect(vm.notification(vm.proposals[0]!)).toEqual({
      title: "Remplacement proposé",
      body: "Mathématiques · 1AC-A · Lundi 14 septembre 08:00 – 09:00",
    });
  });

  it("speaks Arabic", async () => {
    const vm = new TeacherViewModel(new FakeServer().client(), 2, "2026-09-14");
    vm.setLang("ar");
    await vm.load();
    expect(vm.greeting).toBe("مرحبا M. Amrani");
    expect(vm.sessionCount).toBe("لا توجد حصص اليوم");
    expect(vm.proposalCard!.kicker).toBe("تعويض مقترح");
    // Times stay in order inside Arabic text.
    expect(vm.proposalCard!.when).toBe("الإثنين 14 شتنبر · \u206608:00 – 09:00\u2069");
    const proposal = new ProposalViewModel(new FakeServer().client(), 2, vm.proposals[0]!, vm.instance);
    proposal.setLang("ar");
    expect(proposal.instructions).toBe("\u2068Chapitre 3, exercices 1 à 4.\u2069");
  });

  it("reports an unknown teacher", async () => {
    const vm = new TeacherViewModel(new FakeServer().client(), 99, "2026-09-14");
    await vm.load();
    expect(vm.error).toContain("not found");
    expect(vm.today).toBeNull();
  });

  it("tells which proposals are new", async () => {
    const server = new FakeServer();
    const vm = new TeacherViewModel(server.client(), 2, "2026-09-14");
    await vm.load();
    const key = proposalKey(vm.proposals[0]!);
    expect(key).toBe("1:2026-09-14:1");
    expect(newProposals(new Set(), vm.proposals)).toHaveLength(1);
    expect(newProposals(new Set([key]), vm.proposals)).toHaveLength(0);
  });
});

describe("ProposalViewModel", () => {
  async function open(server = new FakeServer()) {
    const day = new TeacherViewModel(server.client(), 2, "2026-09-14");
    await day.load();
    return { server, day, vm: new ProposalViewModel(server.client(), 2, day.proposals[0]!, day.instance) };
  }

  it("explains the choice", async () => {
    const { vm } = await open();
    expect(vm.title).toBe("Mathématiques · 1AC-A");
    expect(vm.when).toBe("Lundi 14 septembre · 08:00 – 09:00");
    expect(vm.room).toBe("Salle 101");
    expect(vm.replacing).toBe("Remplace M. Alami");
    expect(vm.reasons).toEqual([
      "Vous enseignez cette matière",
      "Vous êtes libre à cette heure",
      "Charge la plus basse cette semaine (12 h / 44 h)",
    ]);
    expect(vm.instructions).toBe("Chapitre 3, exercices 1 à 4.");
  });

  it("accepts, and the cover moves into the day", async () => {
    const { server, day, vm } = await open();
    await vm.accept();
    expect(vm.state).toBe("accepted");
    expect(vm.outcome).toEqual({ text: "Remplacement accepté : il apparaît dans votre journée.", tone: "ok" });
    expect(server.answers).toEqual([{ absence: 1, date: "2026-09-14", lesson: 1, accept: true }]);
    // A second tap sends nothing.
    await vm.accept();
    expect(server.answers).toHaveLength(1);
    await day.load();
    expect(day.proposalCard).toBeNull();
    expect(day.today!.rows[0]!.tone).toBe("cover");
    expect(day.today!.rows[0]!.note).toBe("Remplacement de M. Alami");
    expect(day.weekLoad).toBe("3 h / 44 h");
    expect(day.sessionCount).toBe("1 séance aujourd'hui");
  });

  it("declines: the next option goes to someone else, or to study", async () => {
    const { vm } = await open();
    await vm.decline();
    expect(vm.state).toBe("declined");
    expect(vm.outcome!.text).toContain("un autre enseignant");

    const server = new FakeServer();
    server.nextAfterDecline = { kind: "study", supervisor: null };
    const alone = (await open(server)).vm;
    await alone.decline();
    expect(alone.state).toBe("declined_study");
    expect(alone.outcome!.text).toContain("étude surveillée");
  });

  it("shows the server's refusal and lets the teacher try again", async () => {
    const { server, vm } = await open();
    server.proposals = [];
    await vm.accept();
    expect(vm.state).toBe("idle");
    expect(vm.error).toContain("no longer proposed");
  });
});

describe("AbsenceRequestViewModel", () => {
  it("checks the dates and sends the absence with its instructions", async () => {
    const server = new FakeServer();
    const vm = new AbsenceRequestViewModel(server.client(), 1, "2026-09-21");
    expect(vm.first).toBe("2026-09-21");
    vm.set("last", "21/09/2026");
    expect(vm.canSend).toBe(false);
    expect(await vm.submit()).toBe(false);
    expect(vm.error).toBe("Date attendue au format AAAA-MM-JJ.");

    vm.set("last", "2026-09-22");
    vm.set("reason", "Formation");
    vm.set("instructions", "Exercices page 12");
    expect(await vm.submit()).toBe(true);
    expect(vm.notice).toContain("2 séances à couvrir");
    expect(server.absences[0]).toMatchObject({
      teacher: 1,
      first: "2026-09-21",
      last: "2026-09-22",
      reason: "Formation",
      instructions: "Exercices page 12",
    });
    expect(vm.reason).toBe("");
  });
});

describe("ProfileViewModel", () => {
  it("lists the teachers of the server and cleans the settings", async () => {
    const server = new FakeServer();
    const vm = new ProfileViewModel(
      { serverUrl: " http://edt.test/ ", teacher: null, lang: "fr", date: "" },
      () => server.client(),
    );
    await vm.loadTeachers();
    expect(vm.teachers.map((t) => t.name)).toEqual(["M. Alami", "M. Amrani"]);
    vm.set("teacher", 2);
    vm.set("date", "2026-09-14");
    expect(vm.dateValid).toBe(true);
    expect(vm.settings).toEqual({ serverUrl: "http://edt.test", teacher: 2, lang: "fr", date: "2026-09-14" });
    vm.set("date", "demain");
    expect(vm.dateValid).toBe(false);
  });

  it("says when the server cannot be reached", async () => {
    const vm = new ProfileViewModel({ serverUrl: "http://nowhere", teacher: null, lang: "fr", date: "" }, () => {
      throw new TypeError("Network request failed");
    });
    await vm.loadTeachers();
    expect(vm.error).toBe("Serveur injoignable (Network request failed).");
    expect(vm.teachers).toEqual([]);
  });
});
