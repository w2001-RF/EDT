import { observer } from "mobx-react-lite";
import { useEffect, useState } from "react";
import { createApiClient, type Instance, type Violation } from "@edt/api-client";
import { loadValidator, validate } from "@edt/validator-wasm";
import { messages } from "@edt/core";
import {
  AbsencesViewModel,
  AssistantViewModel,
  CalendarViewModel,
  ShellViewModel,
  VersionsViewModel,
  WeekViewModel,
  type ValidateFn,
} from "@edt/viewmodels";
import { Sidebar } from "./components/Sidebar";
import { WeekPage } from "./pages/WeekPage";
import { CalendarPage } from "./pages/CalendarPage";
import { AbsencesPage } from "./pages/AbsencesPage";
import { VersionsPage } from "./pages/VersionsPage";
import { PlaceholderPage } from "./pages/PlaceholderPage";
import { ConstraintsPage } from "./pages/ConstraintsPage";
import { MessagesContext } from "./i18n";

const api = createApiClient();
const READY = new Set(["week", "calendar", "absences", "versions", "constraints"]);
const LANG_KEY = "edt.lang";

/** `?lang=ar` in the address (a shared link), else the last choice on this browser. */
function initialLang(): string | null {
  const asked = new URLSearchParams(window.location.search).get("lang");
  if (asked) return asked;
  try {
    return window.localStorage.getItem(LANG_KEY);
  } catch {
    return null;
  }
}

/** WASM validator: the grid checks moves with the backend's own Rust code. */
const wasmValidate: ValidateFn = (instance: Instance, timetable) => validate<Violation>(instance, timetable);

function useViewModels() {
  const [vms] = useState(() => {
    const shell = new ShellViewModel(window.location.hash.slice(1), initialLang());
    return {
      shell,
      week: new WeekViewModel(api, wasmValidate),
      calendar: new CalendarViewModel(api),
      absences: new AbsencesViewModel(api),
      versions: new VersionsViewModel(api),
      assistant: new AssistantViewModel(api),
    };
  });
  return vms;
}

export const App = observer(function App() {
  const { shell, week, calendar, absences, versions, assistant } = useViewModels();
  const [validatorReady, setValidatorReady] = useState(false);

  useEffect(() => {
    loadValidator()
      .then(() => setValidatorReady(true))
      .catch((e) => console.warn("WASM validator unavailable, the server still validates every change", e));
  }, []);

  useEffect(() => {
    window.location.hash = shell.route;
  }, [shell.route]);

  // One language for the whole app: text, reading direction, view models
  // (and so the language of the assistant's answers), kept across reloads.
  useEffect(() => {
    const root = document.documentElement;
    root.lang = shell.lang;
    root.dir = shell.dir;
    document.title = messages(shell.lang).title;
    for (const vm of [week, calendar, absences, versions, assistant]) vm.setLang(shell.lang);
    try {
      window.localStorage.setItem(LANG_KEY, shell.lang);
    } catch {
      // Private browsing: the choice lasts for this visit only.
    }
  }, [shell.lang, shell.dir, week, calendar, absences, versions, assistant]);

  const t = messages(shell.lang);
  return (
    <MessagesContext.Provider value={t}>
      <div className="layout">
        <Sidebar shell={shell} />
        <main className="main" id="main">
          <button className="menu-toggle" onClick={shell.toggleMenu} aria-expanded={shell.menuOpen} aria-controls="nav">
            {t.nav.menu}
          </button>
          {shell.route === "week" && <WeekPage vm={week} assistant={assistant} validatorReady={validatorReady} />}
          {shell.route === "calendar" && <CalendarPage vm={calendar} />}
          {shell.route === "absences" && <AbsencesPage vm={absences} />}
          {shell.route === "versions" && <VersionsPage vm={versions} />}
          {shell.route === "constraints" && <ConstraintsPage vm={assistant} />}
          {!READY.has(shell.route) && <PlaceholderPage title={shell.title} />}
        </main>
      </div>
    </MessagesContext.Provider>
  );
});
