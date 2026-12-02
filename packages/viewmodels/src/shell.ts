// ViewModel of the application shell: navigation and language.
import { makeAutoObservable } from "mobx";
import type { Lang } from "@edt/core";

export type Route =
  | "dashboard"
  | "week"
  | "calendar"
  | "absences"
  | "teachers"
  | "rooms"
  | "classes"
  | "constraints"
  | "versions";

export const NAV: { route: Route; label: string; ready: boolean }[] = [
  { route: "dashboard", label: "Tableau de bord", ready: false },
  { route: "week", label: "Semaine type", ready: true },
  { route: "calendar", label: "Calendrier annuel", ready: true },
  { route: "absences", label: "Absences et remplacements", ready: false },
  { route: "teachers", label: "Enseignants", ready: false },
  { route: "rooms", label: "Salles et terrains", ready: false },
  { route: "classes", label: "Classes et effectifs", ready: false },
  { route: "constraints", label: "Contraintes", ready: false },
  { route: "versions", label: "Versions", ready: false },
];

export class ShellViewModel {
  route: Route = "week";
  lang: Lang = "fr";
  menuOpen = false;

  constructor(initial?: string) {
    if (initial && NAV.some((n) => n.route === initial)) this.route = initial as Route;
    makeAutoObservable(this, {}, { autoBind: true });
  }

  navigate(route: Route): void {
    this.route = route;
    this.menuOpen = false;
  }

  setLang(lang: Lang): void {
    this.lang = lang;
  }

  toggleMenu(): void {
    this.menuOpen = !this.menuOpen;
  }

  get title(): string {
    return NAV.find((n) => n.route === this.route)?.label ?? "";
  }
}
