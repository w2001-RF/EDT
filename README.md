# EDT — Générateur d'emplois du temps annuels (École Plus)

Moteur Rust qui produit, pour chaque classe, un emploi du temps annuel daté en trois étages :

1. **Semaine type** optimisée (`edt-solver`)
2. **Dépliage** sur les jours réellement travaillés de l'année (`edt-calendar`)
3. **Réparation** lors des absences (`edt-repair`)

Documentation : [architecture](docs/architecture.md) · [spécification des écrans](docs/specification-ecrans.md) · [maquettes](docs/maquettes/maquettes-edt.html)

## État : phase 1 terminée (MVP web hebdomadaire)

| Brique | État |
| --- | --- |
| `edt-domain` | Entités, grille hebdomadaire, DSL de contraintes (`ConstraintSpec`), traits de repository, versions brouillon/validée |
| `edt-validator` (+ `edt-validator-wasm`) | Contrôle des contraintes dures, natif et compilé en WebAssembly pour le navigateur |
| `edt-calendar` | Classement des jours, fêtes provisoires, grille Ramadan, dépliage, volumes et déficits ; préréglage 2026-2027 |
| `edt-solver` | Backend **CP-SAT** (OR-Tools via `python/cpsat-runner`) avec démarrage à chaud, explication des infaisabilités (noyau minimal) ; backend glouton de secours |
| `edt-persistence` | SeaORM 2 (PostgreSQL, MySQL/MariaDB, SQLite), migrations, `SqlStore`, `QueryCatalog` par dialecte |
| `edt-application` | Génération (épinglage, hint), édition de séance, validation de version, exports CSV et **FET** (`.fet`), dépliage annuel |
| `edt-api` | API axum documentée en OpenAPI (`/api/openapi.json`) ; sert aussi l'application web |
| `packages/*` | Client API typé (généré depuis l'OpenAPI), `core` (formatage, couleurs), ViewModels MobX testés, validateur WASM |
| `apps/web` | React 19 + Vite : écrans « Semaine type » (générer, épingler, déplacer avec contrôle WASM, valider, exporter) et « Calendrier annuel » |
| `edt-repair`, `edt-cache`, `edt-worker`, `edt-desktop`, `apps/mobile`, IA | Phases suivantes |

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
cargo test --workspace              # SQLite toujours ; PostgreSQL/MySQL si EDT_TEST_POSTGRES_URL / EDT_TEST_MYSQL_URL
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
pnpm -r typecheck && pnpm -r test   # ViewModels (vitest) + validateur WASM
pnpm --filter @edt/api-client generate   # régénère openapi.json + types TS après un changement d'API
cd python/ai-service && uv sync     # ajouter --system-certs derrière un proxy TLS
```
