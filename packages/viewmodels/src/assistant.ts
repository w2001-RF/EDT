// ViewModel of the AI assistant (Semaine type panel) and of the "Contraintes"
// screen: plain sentence -> typed constraint shown for confirmation, conflict
// explanations and "what if" scenarios. The engine solves; the assistant only
// translates and explains, and nothing is recorded without "Confirmer".
import { makeAutoObservable, runInAction } from "mobx";
import {
  ApiError,
  unwrap,
  type ApiClient,
  type Conflict,
  type ConstraintProposal,
  type ConstraintSpec,
  type Explanation,
  type Instance,
  type Lang,
  type StoredConstraint,
  type WhatIfRequest,
  type WhatIfResult,
} from "@edt/api-client";
import { dayName, messages } from "@edt/core";
import { diffSummary } from "./diff";

/** Sentence for a constraint, with names (same wording as the engine in French). */
export function describeConstraint(instance: Instance | null, spec: ConstraintSpec, lang: Lang = "fr"): string {
  const m = messages(lang).constraint;
  const teacher = (id: number) => instance?.teachers.find((t) => t.id === id)?.name ?? m.teacher(id);
  const subject = (id: number) => instance?.subjects.find((s) => s.id === id)?.name ?? m.subject(id);
  const cls = (id: number) => instance?.classes.find((c) => c.id === id)?.code ?? m.class(id);
  let text: string;
  switch (spec.type) {
    case "TeacherUnavailable":
      text = m.unavailable(
        teacher(spec.teacher),
        m.dayInText(dayName(spec.day, lang)),
        spec.half_day ? m.halfDay[spec.half_day] : null,
      );
      break;
    case "SubjectInMorning":
      text = m.inMorning(subject(spec.subject));
      break;
    case "MaxDailyHours":
      text = m.maxDaily(cls(spec.class), subject(spec.subject), spec.max);
      break;
    case "TeacherMaxGaps":
      text = m.maxGaps(teacher(spec.teacher), spec.max_per_week);
      break;
  }
  const strength = spec.strength.kind === "hard" ? m.hard : m.soft(spec.strength.weight);
  return `${text} (${strength})`;
}

/** Short technical form shown under the sentence, as in the mockup. */
export function constraintCode(instance: Instance | null, spec: ConstraintSpec, lang: Lang = "fr"): string {
  const m = messages(lang).constraint;
  const teacher = (id: number) => instance?.teachers.find((t) => t.id === id)?.name ?? `#${id}`;
  const subject = (id: number) => instance?.subjects.find((s) => s.id === id)?.name ?? `#${id}`;
  const strength = spec.strength.kind === "hard" ? m.codeHard : m.codeSoft(spec.strength.weight);
  switch (spec.type) {
    case "TeacherUnavailable":
      return `TeacherUnavailable { ${teacher(spec.teacher)}, ${spec.day}${spec.half_day ? `, ${m.halfDay[spec.half_day]}` : ""}, ${strength} }`;
    case "SubjectInMorning":
      return `SubjectInMorning { ${subject(spec.subject)}, ${strength} }`;
    case "MaxDailyHours":
      return `MaxDailyHours { ${m.class(spec.class)}, ${subject(spec.subject)}, ${messages(lang).format.hours(spec.max)}, ${strength} }`;
    case "TeacherMaxGaps":
      return `TeacherMaxGaps { ${teacher(spec.teacher)}, ${spec.max_per_week}, ${strength} }`;
  }
}

export interface ScenarioView {
  title: string;
  feasible: boolean;
  /** Assistant summary, or the engine's figures when the assistant is off. */
  summary: string;
  figures: string;
}

export type AssistantBusy = "load" | "propose" | "confirm" | "explain" | "whatif" | "delete" | null;

export class AssistantViewModel {
  instance: Instance | null = null;
  constraints: StoredConstraint[] = [];
  text = "";
  lang: Lang = "fr";
  proposal: ConstraintProposal | null = null;
  /** Sentence the proposal was made from (recorded with the constraint). */
  proposalText = "";
  explanation: Explanation | null = null;
  scenario: ScenarioView | null = null;
  busy: AssistantBusy = null;
  error: string | null = null;
  notice: string | null = null;

  constructor(private readonly api: ApiClient) {
    makeAutoObservable<AssistantViewModel, "api">(this, { api: false }, { autoBind: true });
  }

  /** Text in the current language. */
  get m() {
    return messages(this.lang).assistant;
  }

  private async run(label: AssistantBusy, action: () => Promise<void>): Promise<void> {
    this.busy = label;
    this.error = null;
    this.notice = null;
    try {
      await action();
    } catch (e) {
      runInAction(() => (this.error = message(e, this.lang)));
    } finally {
      runInAction(() => (this.busy = null));
    }
  }

  async load(): Promise<void> {
    await this.run("load", async () => {
      const instance = unwrap(await this.api.GET("/api/instance"));
      const constraints = unwrap(await this.api.GET("/api/constraints"));
      runInAction(() => {
        this.instance = instance;
        this.constraints = constraints;
      });
    });
  }

  setText(text: string): void {
    this.text = text;
  }

  setLang(lang: Lang): void {
    this.lang = lang;
  }

  // ---------------------------------------------------------- proposals

  async propose(): Promise<void> {
    const text = this.text.trim();
    if (!text) {
      this.error = this.m.emptyText;
      return;
    }
    await this.run("propose", async () => {
      if (!this.instance) this.instance = unwrap(await this.api.GET("/api/instance"));
      const proposal = unwrap(await this.api.POST("/api/assistant/propose-constraint", { body: { text, lang: this.lang } }));
      runInAction(() => {
        this.proposal = proposal;
        this.proposalText = text;
        this.scenario = null;
      });
    });
  }

  /** The proposal can be recorded: a constraint the engine accepts. */
  get canConfirm(): boolean {
    return !!this.proposal?.constraint && this.proposal.problems.length === 0;
  }

  get proposalCode(): string {
    const c = this.proposal?.constraint;
    return c ? constraintCode(this.instance, c, this.lang) : "";
  }

  async confirm(): Promise<void> {
    const spec = this.proposal?.constraint;
    if (!spec || !this.canConfirm) return;
    await this.run("confirm", async () => {
      const stored = unwrap(
        await this.api.POST("/api/constraints", {
          body: { spec, source_text: this.proposalText, from_ai: true },
        }),
      );
      runInAction(() => {
        this.constraints.push(stored);
        this.proposal = null;
        this.text = "";
        this.scenario = null;
        this.notice = this.m.saved;
      });
    });
  }

  reject(): void {
    this.proposal = null;
    this.scenario = null;
  }

  // ---------------------------------------------------------- conflicts

  async explain(conflict: Conflict): Promise<void> {
    await this.run("explain", async () => {
      const explanation = unwrap(
        await this.api.POST("/api/assistant/explain-conflict", { body: { conflict, lang: this.lang } }),
      );
      runInAction(() => (this.explanation = explanation));
    });
  }

  clearExplanation(): void {
    this.explanation = null;
  }

  // ---------------------------------------------------------- what-if

  /** Tests the proposal against the current timetable, without recording it. */
  async tryProposal(): Promise<void> {
    const spec = this.proposal?.constraint;
    if (!spec) return;
    await this.whatIf(this.m.ifAdded(this.proposal?.description ?? constraintCode(this.instance, spec, this.lang)), {
      add: [spec],
    });
  }

  /** What the timetable would look like without a recorded constraint. */
  async tryWithout(id: number): Promise<void> {
    const c = this.constraints.find((x) => x.id === id);
    const what = c ? describeConstraint(this.instance, c.spec, this.lang) : messages(this.lang).constraint.constraint(id);
    await this.whatIf(this.m.without(what), { remove: [id] });
  }

  /**
   * Solves the scenario. With the assistant, the summary is written by it;
   * if the assistant is off (503) the engine's figures are shown alone.
   */
  private async whatIf(title: string, request: WhatIfRequest): Promise<void> {
    await this.run("whatif", async () => {
      const asked = await this.api.POST("/api/assistant/what-if", { body: { ...request, lang: this.lang } });
      if (asked.response.status === 503) {
        const result = unwrap(await this.api.POST("/api/what-if", { body: request }));
        runInAction(() => (this.scenario = scenarioView(title, result, null, this.lang)));
        return;
      }
      const advice = unwrap(asked);
      runInAction(() => (this.scenario = scenarioView(title, advice.result, advice.summary, this.lang)));
    });
  }

  clearScenario(): void {
    this.scenario = null;
  }

  // ---------------------------------------------------------- list

  get rows() {
    return this.constraints.map((c) => ({
      id: c.id,
      text: describeConstraint(this.instance, c.spec, this.lang),
      source: c.source_text ?? null,
      fromAi: c.from_ai,
      hard: c.spec.strength.kind === "hard",
    }));
  }

  async remove(id: number): Promise<void> {
    await this.run("delete", async () => {
      const r = await this.api.DELETE("/api/constraints/{id}", { params: { path: { id } } });
      if (!r.response.ok) unwrap(r);
      runInAction(() => {
        this.constraints = this.constraints.filter((c) => c.id !== id);
        this.notice = this.m.deleted;
      });
    });
  }

  dismiss(): void {
    this.error = null;
    this.notice = null;
  }
}

function scenarioView(title: string, result: WhatIfResult, summary: string | null, lang: Lang): ScenarioView {
  const m = messages(lang).assistant;
  const figures = result.feasible
    ? result.diff
      ? diffSummary(result.diff, lang)
      : m.feasibleFigures
    : m.infeasibleFigures(result.conflict?.reason ?? null);
  return { title, feasible: result.feasible, summary: summary ?? figures, figures };
}

function message(e: unknown, lang: Lang): string {
  if (e instanceof ApiError && e.status === 503) return messages(lang).assistant.unavailable(e.message);
  return e instanceof Error ? e.message : String(e);
}
