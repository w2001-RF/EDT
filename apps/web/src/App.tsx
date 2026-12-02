import { observer } from "mobx-react-lite";
import { useEffect, useState } from "react";
import { createApiClient, type Instance, type Violation } from "@edt/api-client";
import { loadValidator, validate } from "@edt/validator-wasm";
import { CalendarViewModel, ShellViewModel, WeekViewModel, type ValidateFn } from "@edt/viewmodels";
import { Sidebar } from "./components/Sidebar";
import { WeekPage } from "./pages/WeekPage";
import { CalendarPage } from "./pages/CalendarPage";
import { PlaceholderPage } from "./pages/PlaceholderPage";

const api = createApiClient();

/** WASM validator: the grid checks moves with the backend's own Rust code. */
const wasmValidate: ValidateFn = (instance: Instance, timetable) => validate<Violation>(instance, timetable);

function useViewModels() {
  const [vms] = useState(() => {
    const shell = new ShellViewModel(window.location.hash.slice(1));
    return { shell, week: new WeekViewModel(api, wasmValidate), calendar: new CalendarViewModel(api) };
  });
  return vms;
}

export const App = observer(function App() {
  const { shell, week, calendar } = useViewModels();
  const [validatorReady, setValidatorReady] = useState(false);

  useEffect(() => {
    loadValidator()
      .then(() => setValidatorReady(true))
      .catch((e) => console.warn("WASM validator unavailable, the server still validates every change", e));
  }, []);

  useEffect(() => {
    window.location.hash = shell.route;
    document.documentElement.lang = shell.lang;
    week.setLang(shell.lang);
  }, [shell.route, shell.lang, week]);

  return (
    <div className="layout">
      <Sidebar shell={shell} />
      <main className="main" id="main">
        <button className="menu-toggle" onClick={shell.toggleMenu} aria-expanded={shell.menuOpen} aria-controls="nav">
          Menu
        </button>
        {shell.route === "week" && <WeekPage vm={week} validatorReady={validatorReady} />}
        {shell.route === "calendar" && <CalendarPage vm={calendar} />}
        {shell.route !== "week" && shell.route !== "calendar" && <PlaceholderPage title={shell.title} route={shell.route} />}
      </main>
    </div>
  );
});
