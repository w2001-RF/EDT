// ViewModel of the "Versions" screen: every saved version and its diff.
import { makeAutoObservable, runInAction } from "mobx";
import { unwrap, type ApiClient, type Instance, type VersionDiff, type VersionInfo } from "@edt/api-client";
import { formatDate, formatDuration, messages, type Lang } from "@edt/core";
import { diffLines, diffSummary, type DiffLine } from "./diff";

export interface VersionRow {
  id: number;
  label: string;
  status: string;
  validated: boolean;
  /** "Semaine de base" or "Période du … au …" */
  scope: string;
  origin: string;
  created: string;
  selected: boolean;
}

export class VersionsViewModel {
  versions: VersionInfo[] = [];
  instance: Instance | null = null;
  selectedId: number | null = null;
  diff: VersionDiff | null = null;
  loading = false;
  error: string | null = null;
  lang: Lang = "fr";
  /** The diff is missing because this is the first version. */
  private first = false;

  constructor(private readonly api: ApiClient) {
    makeAutoObservable<VersionsViewModel, "api">(this, { api: false }, { autoBind: true });
  }

  setLang(lang: Lang): void {
    this.lang = lang;
  }

  async load(): Promise<void> {
    this.loading = true;
    this.error = null;
    try {
      const instance = unwrap(await this.api.GET("/api/instance"));
      const versions = unwrap(await this.api.GET("/api/timetables"));
      runInAction(() => {
        this.instance = instance;
        this.versions = versions;
      });
      const first = this.selectedId ?? versions[0]?.id;
      if (first != null) await this.select(first);
    } catch (e) {
      runInAction(() => (this.error = e instanceof Error ? e.message : String(e)));
    } finally {
      runInAction(() => (this.loading = false));
    }
  }

  async select(id: number): Promise<void> {
    this.selectedId = id;
    this.diff = null;
    this.first = false;
    const res = await this.api.GET("/api/timetables/{id}/diff", { params: { path: { id } } });
    runInAction(() => {
      if (res.response.status === 400) this.first = true;
      else this.diff = unwrap(res);
    });
  }

  /** Why there is no diff (first version). */
  get diffNote(): string | null {
    return this.first ? messages(this.lang).versions.firstVersion : null;
  }

  get rows(): VersionRow[] {
    const lang = this.lang;
    const m = messages(lang);
    return this.versions.map((v) => ({
      id: v.id,
      label: v.label,
      status: v.status === "validated" ? m.common.validated : m.common.draft,
      validated: v.status === "validated",
      scope: v.period
        ? m.versions.periodScope(formatDate(v.period.first, true, lang), formatDate(v.period.last, true, lang))
        : m.versions.baseWeek,
      origin:
        `${v.backend}` +
        (v.solve_ms != null ? ` · ${formatDuration(v.solve_ms, lang)}` : "") +
        (v.parent != null ? m.versions.since(this.versions.find((p) => p.id === v.parent)?.label ?? `#${v.parent}`) : ""),
      created: formatDate(v.created_at.slice(0, 10), true, lang),
      selected: v.id === this.selectedId,
    }));
  }

  get summary(): string {
    return this.diff ? diffSummary(this.diff.diff, this.lang) : "";
  }

  get lines(): DiffLine[] {
    return this.diff && this.instance ? diffLines(this.instance, this.diff.diff, this.lang) : [];
  }
}
