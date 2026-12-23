# EDT — Générateur d'emplois du temps annuels (École Plus)

Moteur Rust qui produit, pour chaque classe, un emploi du temps annuel daté en trois étages :

1. **Semaine type** optimisée (`edt-solver`)
2. **Dépliage** sur les jours réellement travaillés de l'année (`edt-calendar`)
3. **Réparation** lors des absences (`edt-repair`)

Documentation : [architecture](docs/architecture.md) · [spécification des écrans](docs/specification-ecrans.md) · [maquettes](docs/maquettes/maquettes-edt.html)

## État : phase 5 en cours (application mobile des enseignants)

| Brique | État |
| --- | --- |
| `edt-domain` | Entités, grille hebdomadaire, DSL de contraintes (`ConstraintSpec`), traits de repository, versions brouillon/validée, versions de période (remplaçant par séance), absences et remplacements, diff de versions |
| `edt-validator` (+ `edt-validator-wasm`) | Contrôle des contraintes dures, natif et compilé en WebAssembly pour le navigateur |
| `edt-calendar` | Classement des jours, fêtes provisoires (confirmation), jours exceptionnels, grille Ramadan, dépliage par période, **compteurs de volume** (cible, planifié, heures perdues par cause) ; calendrier stocké en base, préréglage 2026-2027 |
| `edt-solver` | Backend **CP-SAT** (OR-Tools via `python/cpsat-runner`) avec démarrage à chaud, explication des infaisabilités (noyau minimal), **pénalité par changement** (perturbation minimale) ; backend glouton de secours |
| `edt-repair` | Absence courte : séances à couvrir, remplaçants qualifiés et libres classés par charge (plafond hebdomadaire), étude surveillée, affectation automatique. Absence longue : vacataire, re-résolution en trois paliers (mêmes créneaux → seules les séances de l'absent bougent → changements minimaux) |
| `edt-cache` | Cache-aside Redis, mémoire (moka) ou désactivé ; vidé à chaque écriture |
| `edt-persistence` | SeaORM 2 (PostgreSQL, MySQL/MariaDB, SQLite), migrations, `SqlStore`, `QueryCatalog` par dialecte |
| `edt-application` | Génération (épinglage, hint), édition de séance, validation de version, exports CSV et **FET** (`.fet`), dépliage annuel, absences (déclarer, proposer, affecter, période longue), diff de versions ; contraintes de l'école, import d'une école complète, scénarios « et si » (rien n'est enregistré), orchestration de l'assistant IA |
| `edt-api` | API axum documentée en OpenAPI (`/api/openapi.json`) ; sert aussi l'application web ; routes des enseignants (`/api/teachers/{id}/week`, `/proposals`, `/proposals/answer`) |
| `packages/*` | Client API typé (généré depuis l'OpenAPI), `core` (formatage, couleurs, dates), ViewModels MobX testés, validateur WASM |
| `apps/web` | React 19 + Vite : « Semaine type » (avec le panneau Assistant IA), « Calendrier annuel » (volumes, jours exceptionnels, fêtes à confirmer), « Absences et remplacements » (recommandation de l'assistant), « Contraintes » (liste, « Et sans ? »), « Versions » (diff) ; interface en français ou en arabe (de droite à gauche), textes dans `packages/core/src/i18n.ts`, `?lang=ar` dans l'adresse |
| `python/ai-service` | FastAPI sans état, Claude (`claude-opus-5-5`) puis Groq et Ollama en secours (sorties JSON typées, réessais) : phrase → contrainte, explication des conflits, recommandation de remplaçants avec brouillons de messages, résumé d'un scénario |
| `python/data-pipelines` | `edt-data` : classeur Excel de l'école (modèle, nettoyage, contrôles de cohérence, import), statistiques DuckDB (volumes dispensés, charges, remplacements) |
| `edt-desktop` | Application Slint : semaine type par enseignant, classe ou salle (heures, trous), dernière résolution, import Excel, export PDF ; modes **autonome** (SQLite et solveur embarqués, hors ligne) et **connecté** (API de l'école) derrière un même trait `TimetableService` ; français ou arabe (colonnes en miroir) |
| `apps/mobile` | Expo (React Native) pour les enseignants : « Ma journée » (remplacement proposé, séances, charge de la semaine), « Remplacement proposé » (pourquoi vous, consignes, accepter ou refuser), « Semaine », « Absence » (déclarer, laisser des consignes), « Profil » ; notifications locales des nouvelles propositions ; français ou arabe (en miroir) ; ViewModels partagés avec le web dans `packages/viewmodels` |
| `edt-worker`, benchmark Pumpkin/SolverForge (1 bis) | Phases suivantes |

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

Choix de la phase 3 :

- **Rust orchestre, Python traduit.** Les routes `/api/assistant/*` préparent
  les faits (noms résolus), appellent `ai-service`, puis revérifient la réponse :
  une contrainte proposée qui cite un enseignant inconnu est signalée et ne peut
  pas être confirmée ; un message adressé à quelqu'un hors des options est
  rejeté. Le service IA ne lit pas la base et ne garde rien.
- **Confidentialité par les types.** Les faits envoyés pour une absence n'ont
  pas de champ « motif » : le motif ne peut pas partir vers le modèle (testé
  en Rust et en Python).
- **Un seul contrat.** Les modèles Pydantic des deux services Python sont
  générés depuis l'OpenAPI de Rust, comme les types TypeScript.
- **Sans assistant, tout fonctionne.** Sans `ai_service_url`, les routes de
  l'assistant répondent 503 ; « Tester d'abord » et « Et sans ? » passent alors
  par `/api/what-if` et montrent les chiffres du moteur seuls.
- **Import = remplacement.** `POST /api/instance/import` remplace enseignants,
  salles, classes, matières, leçons et contraintes en une transaction ; les
  versions et absences (qui y font référence) sont supprimées, le calendrier
  est conservé ; refus (409) s'il existe une version validée, sauf `replace=true`.

## Démarrer

Prérequis : Rust, Node 24 + pnpm, uv (CP-SAT), `wasm-bindgen-cli 0.2.130`.

```sh
cd python/cpsat-runner && uv sync && cd ../..   # OR-Tools (sinon : solveur glouton)
pnpm install && pnpm --filter @edt/validator-wasm build
cargo run -p edt-api -- seed-demo   # charge l'école de démo (vide la base)
cargo run -p edt-api                # API sur http://127.0.0.1:8080
pnpm --filter @edt/web dev          # interface sur http://localhost:5173 (proxy vers l'API)
```

Assistant IA (facultatif) :

```sh
ant auth login                      # ou : export ANTHROPIC_API_KEY=...
# secours facultatifs : export GROQ_API_KEY=... ; export EDT_AI_OLLAMA_MODEL=qwen3:8b
cd python/ai-service && uv sync && uv run ai-service   # http://127.0.0.1:8090
# puis dans edt.toml : ai_service_url = "http://127.0.0.1:8090"
```

Classeur de l'école :

```sh
cd python/data-pipelines && uv sync
uv run edt-data template ecole.xlsx                    # classeur vide (ou --api URL : l'école actuelle)
uv run edt-data check ecole.xlsx                       # nettoyage + contrôles, sans rien envoyer
uv run edt-data import ecole.xlsx --api http://127.0.0.1:8080 [--replace]
uv run edt-data stats --api http://127.0.0.1:8080 --out stats/   # CSV (séparateur ;)
```

La base vient de `edt.toml` (non versionné ; modèle : `config/edt.example.toml`),
par ex. `database_url = "mysql://root@127.0.0.1:3306/edt"`. Sans fichier : SQLite.

En production, `pnpm --filter @edt/web build` puis `web_dir = "apps/web/dist"` :
l'API sert l'interface. Docker : `docker compose up -d --build` (voir
[deploy/README.md](deploy/README.md)).

### Application desktop

```sh
cargo run -p edt-desktop -- seed-demo   # base locale (edt.sqlite du dossier de données utilisateur) avec l'école de démo
cargo run -p edt-desktop                # mode autonome ; bascule « Connecté au serveur » dans la barre d'outils
```

Réglages : `edt-desktop.toml` (modèle : `config/edt-desktop.example.toml`) ou
variables `EDT_DESKTOP_*` (`EDT_DESKTOP_MODE=connected`,
`EDT_DESKTOP_SERVER_URL=http://serveur:8080`, `EDT_DESKTOP_LANG=ar`).
« Importer Excel » passe par `edt-data check --json` (uv requis) ;
« Exporter PDF » écrit la semaine affichée (en français). Paquets
d'installation : `cargo install cargo-packager --locked` puis
`cargo packager --release -p edt-desktop` (fait par la CI sur Windows, macOS
et Linux).

Choix de la phase 4 :

- **Un trait, deux adaptateurs.** `InProcessService` appelle les cas
  d'usage sur la base SQLite locale ; `HttpService` appelle l'API. Les deux
  passent le même test (résoudre, recharger, importer, refus sans
  confirmation quand une version est validée).
- **ViewModel sans Slint.** `DesktopViewModel` produit des vues en Rust pur
  (liste, grille, panneau, barre d'état) testées sans fenêtre ; `ui.rs` les
  recopie dans les propriétés Slint et exécute les appels sur tokio.
- **Pas de synchronisation automatique.** En mode autonome, les données
  restent sur le poste ; le mode connecté travaille directement sur le
  serveur. Envoyer une version locale au serveur n'existe pas encore.

### Application mobile

```sh
pnpm --filter @edt/mobile start          # Expo : QR code pour Expo Go (Android, iPhone)
pnpm --filter @edt/mobile web            # aperçu dans le navigateur
```

Le téléphone doit joindre l'API sur le réseau de l'école : lancer l'API avec
`bind = "0.0.0.0:8080"`, puis dans « Profil » saisir `http://<adresse du
serveur>:8080`, choisir son nom et enregistrer. « Date affichée » sert aux
essais avec l'école de démo (absence de M. Tazi les 14 et 15 septembre 2026 :
affecter ses séances dans le web, puis ouvrir l'appli en tant que remplaçant à
cette date). L'aperçu web doit être servi par l'API elle-même
(`expo export --platform web` puis `web_dir` vers ce dossier) : l'API
n'autorise pas les autres origines. Builds installables : EAS Build
(`eas build`), non configuré.

Choix de la phase 5 :

- **Une affectation est une proposition.** Le choix de la direction (à la
  main ou automatique) est *proposé* au remplaçant, qui accepte ou refuse dans
  l'appli. Un refus passe la séance à l'option suivante, proposée à un autre
  enseignant (ou étude surveillée si personne n'est libre) ; celui qui a
  refusé n'est plus proposé pour cette séance. La page web des absences
  affiche « en attente de réponse ».
- **Consignes, pas motif.** L'absence porte un champ `instructions` montré
  au remplaçant ; le motif reste à la direction. Ni l'un ni l'autre n'est
  envoyé à l'assistant IA.
- **Notifications sans service externe.** L'appli interroge l'API chaque
  minute quand elle est ouverte (et au retour au premier plan) et affiche une
  notification locale ; aucun service de push (Expo, FCM, APNs) ne reçoit de
  données. Conséquence : pas d'alerte quand l'appli est fermée.
- **Pas encore de connexion.** Chaque enseignant choisit son nom dans
  « Profil » ; quiconque joint l'API peut répondre pour un autre. Acceptable
  pour un essai sur le réseau de l'école, à remplacer par une vraie
  authentification avant tout usage plus large.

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
pnpm --filter @edt/api-client generate   # régénère openapi.json, types TS et modèles Pydantic après un changement d'API
cd python/ai-service && uv run pytest     # idem dans python/data-pipelines ; UV_SYSTEM_CERTS=1 derrière un proxy TLS
```
