// ViewModel of the application shell: navigation and language.
import { makeAutoObservable } from "mobx";
import { isLang, messages, type Lang } from "@edt/core";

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

export const NAV: { route: Route; ready: boolean }[] = [
  { route: "dashboard", ready: false },
  { route: "week", ready: true },
  { route: "calendar", ready: true },
  { route: "absences", ready: true },
  { route: "teachers", ready: false },
  { route: "rooms", ready: false },
  { route: "classes", ready: false },
  { route: "constraints", ready: true },
  { route: "versions", ready: true },
];

export class ShellViewModel {
  route: Route = "week";
  lang: Lang = "fr";
  menuOpen = false;

  constructor(initial?: string, lang?: string | null) {
    if (initial && NAV.some((n) => n.route === initial)) this.route = initial as Route;
    if (isLang(lang)) this.lang = lang;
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

  /** Menu entries in the current language. */
  get nav(): { route: Route; label: string; ready: boolean }[] {
    const m = messages(this.lang).nav;
    return NAV.map((n) => ({ ...n, label: m[n.route] }));
  }

  get title(): string {
    return messages(this.lang).nav[this.route];
  }

  get dir(): "ltr" | "rtl" {
    return messages(this.lang).dir;
  }
}
