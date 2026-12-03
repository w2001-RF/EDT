# EDT — Générateur d'emplois du temps annuels (École Plus)

Moteur Rust qui produit, pour chaque classe, un emploi du temps annuel daté en trois étages :

1. **Semaine type** optimisée (`edt-solver`)
2. **Dépliage** sur les jours réellement travaillés de l'année (`edt-calendar`)
3. **Réparation** lors des absences (`edt-repair`)

Documentation : [architecture](docs/architecture.md) · [spécification des écrans](docs/specification-ecrans.md) · [maquettes](docs/maquettes/maquettes-edt.html)

## État : phase 2 terminée (annuel, absences, versions)

| Brique | État |
| --- | --- |
| `edt-domain` | Entités, grille hebdomadaire, DSL de contraintes (`ConstraintSpec`), traits de repository, versions brouillon/validée, versions de période (remplaçant par séance), absences et remplacements, diff de versions |
| `edt-validator` (+ `edt-validator-wasm`) | Contrôle des contraintes dures, natif et compilé en WebAssembly pour le navigateur |
| `edt-calendar` | Classement des jours, fêtes provisoires (confirmation), jours exceptionnels, grille Ramadan, dépliage par période, **compteurs de volume** (cible, planifié, heures perdues par cause) ; calendrier stocké en base, préréglage 2026-2027 |
| `edt-solver` | Backend **CP-SAT** (OR-Tools via `python/cpsat-runner`) avec démarrage à chaud, explication des infaisabilités (noyau minimal), **pénalité par changement** (perturbation minimale) ; backend glouton de secours |
| `edt-repair` | Absence courte : séances à couvrir, remplaçants qualifiés et libres classés par charge (plafond hebdomadaire), étude surveillée, affectation automatique. Absence longue : vacataire, re-résolution en trois paliers (mêmes créneaux → seules les séances de l'absent bougent → changements minimaux) |
| `edt-cache` | Cache-aside Redis, mémoire (moka) ou désactivé ; vidé à chaque écriture |
| `edt-persistence` | SeaORM 2 (PostgreSQL, MySQL/MariaDB, SQLite), migrations, `SqlStore`, `QueryCatalog` par dialecte |
| `edt-application` | Génération (épinglage, hint), édition de séance, validation de version, exports CSV et **FET** (`.fet`), dépliage annuel, absences (déclarer, proposer, affecter, période longue), diff de versions |
| `edt-api` | API axum documentée en OpenAPI (`/api/openapi.json`) ; sert aussi l'application web |
| `packages/*` | Client API typé (généré depuis l'OpenAPI), `core` (formatage, couleurs, dates), ViewModels MobX testés, validateur WASM |
| `apps/web` | React 19 + Vite : « Semaine type », « Calendrier annuel » (volumes, jours exceptionnels, fêtes à confirmer), « Absences et remplacements », « Versions » (diff) |
| `edt-worker`, `edt-desktop`, `apps/mobile`, IA, benchmark Pumpkin/SolverForge (1 bis) | Phases suivantes |

Choix de la phase 2 :

- **Remplaçants sans MIP.** L'architecture prévoyait `good_lp` + HiGHS pour
  l'affectation. Pour une absence, les séances d'un même enseignant ne se
  chevauchent jamais : le classement par séance (qualifié, libre, sous le
  plafond, charge la plus basse) suffit, en pur Rust, sans dépendance C++.
  Le MIP reste possible derrière la même fonction si plusieurs absences
  simultanées l'exigent.
- **Version de période.** Une absence longue produit une version datée
  (`period`) qui remplace la semaine de base sur ses dates une fois validée ;
  le remplaçant est une substitution d'enseignant par séance, donc le
  validateur (y compris WASM) est inchangé.
- **Cibles annuelles.** Sans les grilles horaires officielles (AREF), la cible
  est le volume nominal de la semaine type ; l'écart montre les heures perdues
  (fériés, fêtes provisoires, jours exceptionnels, Ramadan, absences non
  remplacées).

## Démarrer

Prérequis : Rust, Node 24 + pnpm, uv (CP-SAT), `wasm-bindgen-cli 0.2.130`.

```sh
cd python/cpsat-runner && uv sync && cd ../..   # OR-Tools (sinon : solveur glouton)
pnpm install && pnpm --filter @edt/validator-wasm build
cargo run -p edt-api -- seed-demo   # charge l'école de démo (vide la base)
cargo run -p edt-api                # API sur http://127.0.0.1:8080
pnpm --filter @edt/web dev          # interface sur http://localhost:5173 (proxy vers l'API)
```

La base vient de `edt.toml` (non versionné ; modèle : `config/edt.example.toml`),
par ex. `database_url = "mysql://root@127.0.0.1:3306/edt"`. Sans fichier : SQLite.

En production, `pnpm --filter @edt/web build` puis `web_dir = "apps/web/dist"` :
l'API sert l'interface. Docker : `docker compose up -d --build` (voir
[deploy/README.md](deploy/README.md)).

### Comparaison avec FET

`GET /api/instance/export.fet` exporte l'école (salles compatibles, pause
déjeuner, après-midi fermés, indisponibilités, séances épinglées verrouillées).
FET (AGPL) reste un outil externe :
`fet-cl --inputfile=ecole-plus.fet --outputdir=fet-out`.

## Commandes

```sh
cargo test --workspace              # SQLite toujours ; PostgreSQL/MySQL/Redis si EDT_TEST_POSTGRES_URL / EDT_TEST_MYSQL_URL / EDT_TEST_REDIS_URL
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
pnpm -r typecheck && pnpm -r test   # ViewModels (vitest) + validateur WASM
pnpm --filter @edt/api-client generate   # régénère openapi.json + types TS après un changement d'API
cd python/ai-service && uv sync     # ajouter --system-certs derrière un proxy TLS
```
