import { observer } from "mobx-react-lite";
import { NAV, type ShellViewModel } from "@edt/viewmodels";

export const Sidebar = observer(function Sidebar({ shell }: { shell: ShellViewModel }) {
  return (
    <nav id="nav" className={`sidebar${shell.menuOpen ? " open" : ""}`} aria-label="Navigation principale">
      <div className="brand">
        <div className="logo-tile">
          <img src="/logo-ecole-plus.png" alt="Logo École Plus" />
        </div>
        <div>
          <div className="brand-name">École Plus</div>
          <div className="brand-sub">Emplois du temps · 2026-2027</div>
        </div>
      </div>
      <ul className="nav-list">
        {NAV.map((item) => (
          <li key={item.route}>
            <a
              href={`#${item.route}`}
              aria-current={shell.route === item.route ? "page" : undefined}
              onClick={(e) => {
                e.preventDefault();
                shell.navigate(item.route);
              }}
            >
              {item.label}
              {!item.ready && <span className="soon">bientôt</span>}
            </a>
          </li>
        ))}
      </ul>
      <p className="slogan">Votre réussite est notre priorité</p>
      <div className="langs" role="group" aria-label="Langue">
        <button aria-pressed={shell.lang === "fr"} onClick={() => shell.setLang("fr")}>
          FR
        </button>
        <button aria-pressed={shell.lang === "ar"} onClick={() => shell.setLang("ar")} lang="ar">
          العربية
        </button>
      </div>
    </nav>
  );
});
