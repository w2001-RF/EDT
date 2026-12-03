// ViewModel of the "Versions" screen: every saved version and its diff.
import { makeAutoObservable, runInAction } from "mobx";
import { unwrap, type ApiClient, type Instance, type VersionDiff, type VersionInfo } from "@edt/api-client";
import { formatDate, formatDuration } from "@edt/core";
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
  /** Why there is no diff (first version). */
  diffNote: string | null = null;

  constructor(private readonly api: ApiClient) {
    makeAutoObservable<VersionsViewModel, "api">(this, { api: false }, { autoBind: true });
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
    this.diffNote = null;
    const res = await this.api.GET("/api/timetables/{id}/diff", { params: { path: { id } } });
    runInAction(() => {
      if (res.response.status === 400) this.diffNote = "Première version : rien à comparer.";
      else this.diff = unwrap(res);
    });
  }

  get rows(): VersionRow[] {
    return this.versions.map((v) => ({
      id: v.id,
      label: v.label,
      status: v.status === "validated" ? "Validée" : "Brouillon",
      validated: v.status === "validated",
      scope: v.period
        ? `Période du ${formatDate(v.period.first, true)} au ${formatDate(v.period.last, true)}`
        : "Semaine de base",
      origin:
        `${v.backend}` +
        (v.solve_ms != null ? ` · ${formatDuration(v.solve_ms)}` : "") +
        (v.parent != null ? ` · depuis ${this.versions.find((p) => p.id === v.parent)?.label ?? `#${v.parent}`}` : ""),
      created: formatDate(v.created_at.slice(0, 10), true),
      selected: v.id === this.selectedId,
    }));
  }

  get summary(): string {
    return this.diff ? diffSummary(this.diff.diff) : "";
  }

  get lines(): DiffLine[] {
    return this.diff && this.instance ? diffLines(this.instance, this.diff.diff) : [];
  }
}
