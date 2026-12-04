import { observer } from "mobx-react-lite";
import type { ShellViewModel } from "@edt/viewmodels";
import { useT } from "../i18n";

export const Sidebar = observer(function Sidebar({ shell }: { shell: ShellViewModel }) {
  const t = useT();
  return (
    <nav id="nav" className={`sidebar${shell.menuOpen ? " open" : ""}`} aria-label={t.nav.aria}>
      <div className="brand">
        <div className="logo-tile">
          <img src="/logo-ecole-plus.png" alt={t.nav.logoAlt} />
        </div>
        <div>
          <div className="brand-name" lang="fr">
            École Plus
          </div>
          <div className="brand-sub">{t.nav.sub}</div>
        </div>
      </div>
      <ul className="nav-list">
        {shell.nav.map((item) => (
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
              {!item.ready && <span className="soon">{t.nav.soon}</span>}
            </a>
          </li>
        ))}
      </ul>
      <p className="slogan">{t.nav.slogan}</p>
      <div className="langs" role="group" aria-label={t.nav.langGroup}>
        <button aria-pressed={shell.lang === "fr"} onClick={() => shell.setLang("fr")} lang="fr">
          FR
        </button>
        <button aria-pressed={shell.lang === "ar"} onClick={() => shell.setLang("ar")} lang="ar">
          العربية
        </button>
      </div>
    </nav>
  );
});
