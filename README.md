# EDT — Générateur d'emplois du temps annuels (École Plus)

Moteur Rust qui produit, pour chaque classe, un emploi du temps annuel daté en trois étages :

1. **Semaine type** optimisée (`edt-solver`)
2. **Dépliage** sur les jours réellement travaillés de l'année (`edt-calendar`)
3. **Réparation** lors des absences (`edt-repair`)

Documentation : [architecture](docs/architecture.md) · [spécification des écrans](docs/specification-ecrans.md) · [maquettes](docs/maquettes/maquettes-edt.html)

## État : phase 0 terminée (cadrage et squelette)

| Crate | État |
| --- | --- |
| `edt-domain` | Entités, grille hebdomadaire, DSL de contraintes (`ConstraintSpec`), traits de repository |
| `edt-validator` | Contrôle des contraintes dures (chevauchements, salles, qualification, indisponibilités, plafonds) |
| `edt-calendar` | Classement des jours, fêtes provisoires, grille Ramadan, dépliage, volumes et déficits ; préréglage 2026-2027 |
| `edt-solver` | Trait `TimetableBackend` + backend glouton de référence (CP-SAT en phase 1) |
| `edt-persistence` | SeaORM 2 (PostgreSQL, MySQL/MariaDB, SQLite), migrations, `SqlStore`, `QueryCatalog` par dialecte |
| `edt-application` | Cas d'usage `generate_weekly` (avec épinglage), `expand_calendar` ; données de démo École Plus |
| `edt-api` | API axum : `/health`, `/api/instance`, `/api/timetables/*`, `/api/calendar*` ; config TOML + `EDT_*` |
| `edt-repair`, `edt-cache`, `edt-worker`, `edt-desktop`, `packages/`, `apps/`, `python/` | Squelettes |

## Démarrer

```sh
cargo run -p edt-api -- seed-demo   # crée edt.sqlite avec les données de démo (vide la base)
cargo run -p edt-api                # http://127.0.0.1:8080
curl -X POST http://127.0.0.1:8080/api/timetables/generate
```

Déploiement Docker ou sans Docker : voir [deploy/README.md](deploy/README.md).

## Commandes

```sh
cargo test --workspace              # SQLite toujours ; PostgreSQL/MySQL si EDT_TEST_POSTGRES_URL / EDT_TEST_MYSQL_URL
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
pnpm install && pnpm -r typecheck
cd python/ai-service && uv sync     # ajouter --system-certs derrière un proxy TLS
```
