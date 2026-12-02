# EDT — Générateur d'emplois du temps annuels (École Plus)

Moteur Rust qui produit, pour chaque classe, un emploi du temps annuel daté en trois étages :

1. **Semaine type** optimisée (`edt-solver`)
2. **Dépliage** sur les jours réellement travaillés de l'année (`edt-calendar`)
3. **Réparation** lors des absences (`edt-repair`)

Documentation : [architecture](docs/architecture.md) · [spécification des écrans](docs/specification-ecrans.md) · [maquettes](docs/maquettes/maquettes-edt.html)

## État (phase 0 : cadrage et squelette)

| Crate | État |
| --- | --- |
| `edt-domain` | Entités, grille hebdomadaire, DSL de contraintes (`ConstraintSpec`), traits de repository |
| `edt-validator` | Contrôle des contraintes dures (chevauchements, salles, qualification, indisponibilités, plafonds) |
| `edt-calendar` | Classement des jours, fêtes provisoires, grille Ramadan, dépliage, volumes et déficits ; préréglage 2026-2027 |
| `edt-solver` | Trait `TimetableBackend` + backend glouton de référence (CP-SAT à venir) |
| autres crates, `packages/`, `apps/`, `python/`, `deploy/` | Squelettes vides |

## Commandes

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```

TypeScript (pnpm) et Python (uv) : configurations en place, pas encore de dépendances.
