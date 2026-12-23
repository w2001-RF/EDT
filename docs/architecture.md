# Projet Rust – Générateur d'emplois du temps annuels pour école privée

Dec 2, 2026 · @wassim rifay

## Vision et périmètre

Un moteur écrit en **Rust** qui produit, pour chaque classe d'une école privée (primaire, collège, lycée), un emploi du temps **annuel daté** à partir des ressources humaines (enseignants, qualifications, contrats, absences), des ressources matérielles (salles, labos, terrains de sport) et des effectifs. Le travail se fait en trois étages : une **semaine type** optimisée, un **dépliage** sur les jours réellement travaillés de l'année (vacances, jours fériés, Ramadan), puis la **réparation** du planning lors des absences (remplacements, congés de maternité ou de naissance).

Un assistant IA se branche par-dessus. Il traduit des consignes en langage naturel en contraintes typées, explique pourquoi un planning est impossible et présente les options de remplacement. **Seul le solveur produit le planning** ; le LLM ne fait que traduire, expliquer et proposer.

## Pourquoi Rust

- **Performance de la recherche locale.** Les étapes LNS, recuit simulé ou tabou évaluent des millions de mouvements ; Rust les exécute à vitesse native, et `rayon` parallélise les voisinages sur tous les cœurs sans risque de *data race*.
- **Un seul binaire.** API, worker et solveur se déploient comme des exécutables autonomes, sans JVM ni environnement Python.
- **Typage fort du langage de contraintes.** Le DSL (`enum ConstraintSpec`) est défini une fois en Rust ; `serde` le sérialise et `schemars` en tire le JSON Schema donné au LLM pour l'appel d'outils. Une contrainte qui ne désérialise pas est rejetée avant d'atteindre le solveur.
- **Même validateur côté serveur et navigateur.** Le crate de validation des contraintes dures se compile aussi en **WASM** : la grille en glisser-déposer vérifie chaque déplacement avec exactement le même code que le backend.
- **Contrepartie.** L'écosystème de recherche opérationnelle est plus jeune qu'en Python ou en Java. L'architecture le compense en isolant le solveur derrière un trait, pour pouvoir changer de moteur sans toucher au reste.

## Choix du moteur de résolution en Rust

| Option | Nature / licence | Atouts | Limites | Rôle proposé |
| --- | --- | --- | --- | --- |
| **OR-Tools CP-SAT** depuis Rust | Solveur C++ de référence, Apache 2.0. Crate `cp_sat` (bindings) ou modèle `CpModelProto` généré en Rust avec `prost` | Solveur le plus éprouvé ; contraintes dures et souples ; *hints* ; **assumptions → noyau de contraintes incompatibles** | Le crate `cp_sat` est peu maintenu et exige une installation C++ d'OR-Tools + libprotobuf | **Backend principal du MVP**, appelé via le protobuf (lib liée ou petit service) |
| **Pumpkin** (`pumpkin-solver`) | CP à génération paresseuse de clauses, pur Rust, MIT/Apache, TU Delft | `cargo add` suffit ; contraintes globales (cumulative, disjunctive, element) ; optimisation ; **certificats d'insatisfiabilité** ; backend MiniZinc | Projet académique ; performances sur une grosse école à mesurer | Alternative 100 % Rust, à benchmarker contre CP-SAT |
| **SolverForge** (`solverforge`) | Solveur de planification inspiré de Timefold, Apache 2.0 | Modèle « planning entity / score hard-soft » familier ; recherche locale ; cite le school timetabling dans ses cas d'usage | API 0.x qui change vite ; les premières versions passaient par la JVM Timefold, les récentes se présentent comme natives Rust | Piste pour l'amélioration par recherche locale, à évaluer |
| **good\_lp + HiGHS** | Modeleur MILP (MIT) ; HiGHS lié statiquement | Simple, rapide sur les petits MIP | Linéaire uniquement | **Affectation des remplaçants** et sous-problèmes d'absence |
| **Métaheuristiques maison** | Code Rust du projet | Contrôle total ; LNS qui relâche un jour ou un enseignant puis ré-optimise | À écrire et à tester | Amélioration de la qualité après une première solution faisable |

**Recommandation.** Définir un trait `TimetableBackend` (`solve(&Instance, &Params) -> Result<Solution, Infeasibility>`). Démarrer avec CP-SAT via protobuf, puis brancher Pumpkin et SolverForge sur le même jeu d'instances pour comparer. FET (AGPL) reste un banc de comparaison externe, piloté en ligne de commande via export `.fet`, jamais intégré au code.

## Modélisation en trois étages

1. **`solve_weekly(period)`** : semaine type (ou A/B) par classe. Variables booléennes leçon × créneau, avec un domaine de salles compatibles filtré en amont (capacité ≥ effectif, type de salle). Une variante de grille « Ramadan » est résolue séparément.
2. **`expand_calendar(year)`** : déterministe, sans optimisation. Génère une séance par jour réel en excluant vacances, fériés et jours exceptionnels, puis calcule le volume annuel réellement dispensé par classe et matière et signale les déficits.
3. **`repair(event)`** : absence courte → petit MIP d'affectation de remplaçants qualifiés, libres et sous leurs plafonds ; absence longue (maternité, congé annuel) → nouvelle période, re-résolution de la semaine type avec tout le reste **épinglé** et une pénalité par changement (perturbation minimale). Chaque résolution produit une version datée avec un diff lisible, validée par un humain.

**Contraintes dures** : pas de chevauchement classe / enseignant / salle ; volumes de la grille officielle ; disponibilités et temps partiel ; capacité et type de salle ; dédoublements en parallèle ; blocs consécutifs (EPS 2 h, TP) ; plafonds légaux.

**Contraintes souples** (pondérées) : trous des enseignants et des classes ; répartition d'une matière dans la semaine ; matières exigeantes le matin ; préférences des enseignants ; stabilité par rapport à la version précédente ; équilibre de charge.

Chaque contrainte saisie par l'école est liée à un littéral d'*assumption* : en cas d'échec, le backend renvoie l'ensemble minimal de contraintes en conflit, que l'assistant traduit en phrase claire.

## Architecture en couches

Le code suit six couches, plus une couche transverse d'infrastructure. **Règle de dépendance** : chaque couche ne connaît que celle du dessous. Le domaine ne sait rien du SQL, du HTTP ni de l'interface. La persistance implémente des interfaces (traits) déclarées par le domaine et l'application : c'est l'inversion de dépendance qui permet de changer de base, de cible ou de moteur sans toucher au métier.

| Couche | Contenu | Web | Desktop | Mobile |
| --- | --- | --- | --- | --- |
| **1. UI** | Rendu à l'écran | React (navigateur) | Slint (fenêtres natives) | React Native |
| **2. Presentation** | Vues, ViewModels, contrôleurs d'entrée | Composants React + ViewModels TypeScript partagés | Fichiers `.slint` + ViewModels Rust | Écrans React Native + ViewModels TypeScript partagés |
| **3. Application** | Cas d'usage (`GenerateWeeklyTimetable`, `ExpandCalendar`, `DeclareAbsence`, `ProposeSubstitutes`), services applicatifs, écouteurs d'événements | Rust, exposé par l'API axum | Rust, appelé en direct (mode autonome) ou via l'API (mode connecté) | Via l'API |
| **4. Domain Model** | Entités, value objects, services de domaine (solveur, calendrier, réparation), événements de domaine | Rust, partagé par toutes les cibles | idem | idem (côté serveur) |
| **5. Persistence** | Repositories, query objects, ORM | Rust (SeaORM) | Rust (SeaORM + SQLite) | Serveur |
| **6. Data** | Bases relationnelles, Redis, API LLM | PostgreSQL / MySQL / MariaDB | SQLite embarqué ou serveur distant | Serveur |
| **Infrastructure** (transverse) | Framework, configuration, logs, traces | `tracing`, `figment` (TOML + variables d'env.), OpenTelemetry | idem | Sentry ou équivalent |

## Cibles et partage du code

**Web.** Backend Rust (axum) + frontend React (Vite, TypeScript). En production, le binaire Rust peut aussi servir le build React en fichiers statiques : un seul processus pour une petite école.

**Desktop, 100 % Rust.** Interface en **Slint** : le fichier `.slint` est la Vue, une structure Rust qui expose propriétés et callbacks est le ViewModel, ce qui colle au MVVM. Deux modes, choisis par configuration :

- **Autonome** : couches Application, Domain et Persistence embarquées, base **SQLite** locale, solveur exécuté sur la machine. Fonctionne hors ligne.
- **Connecté** : le même ViewModel appelle l'API du serveur de l'école.

Les deux modes passent par un même trait `TimetableService` avec deux adaptateurs (`InProcessService`, `HttpService`) ; les ViewModels ne savent pas lequel est actif. Les paquets d'installation (`.exe`/`.msi` Windows, `.app`/`.dmg` macOS, `.deb`/`.rpm`/`.AppImage` Linux) sont produits par `cargo-packager` dans la CI, une machine par OS.

**Mobile.** React Native (Expo), architecture **MVVM** :

- **Model** : types du domaine, client API typé et règles métier côté client.
- **ViewModel** : classes observables (MobX) qui exposent l'état et les commandes d'un écran, sans aucun composant d'interface, donc testables sans émulateur.
- **View** : composants React Native « bêtes » qui affichent l'état du ViewModel et lui transmettent les actions.

**Partage web ↔ mobile.** Le web suit le même MVVM : Model et ViewModels vivent dans des packages TypeScript communs, seules les Vues diffèrent (React DOM d'un côté, React Native de l'autre). Les types TypeScript sont générés depuis Rust (spécification OpenAPI produite par `utoipa`), pour qu'aucun type ne soit écrit deux fois.

```
edt/
├─ crates/                 # Rust (workspace Cargo)
│  ├─ edt-domain           # Domain Model : entités, value objects, événements, traits de repository
│  ├─ edt-solver           # services de domaine RO : CP-SAT, Pumpkin, SolverForge, LNS
│  ├─ edt-calendar         # dépliage annuel, fériés provisoires, grille Ramadan
│  ├─ edt-repair           # remplacements, perturbation minimale
│  ├─ edt-validator        # contraintes dures (natif + WASM + module Python)
│  ├─ edt-application      # cas d'usage, services applicatifs, listeners
│  ├─ edt-persistence      # SeaORM, DbGateway, catalogue de requêtes optimisées
│  ├─ edt-cache            # trait Cache : Redis | mémoire | désactivé
│  ├─ edt-api              # Presentation web : axum, DTO, OpenAPI
│  ├─ edt-worker           # exécution des résolutions longues
│  └─ edt-desktop          # Vues Slint + ViewModels Rust
├─ packages/               # TypeScript partagé (pnpm workspaces)
│  ├─ core                 # Model : types générés, règles métier client
│  ├─ api-client           # client HTTP typé (généré depuis OpenAPI)
│  ├─ viewmodels           # ViewModels MVVM partagés web + mobile
│  └─ validator-wasm       # edt-validator compilé en WASM (web)
├─ apps/
│  ├─ web                  # React : Vues
│  └─ mobile               # React Native : Vues
├─ python/
│  ├─ ai-service           # assistant IA (FastAPI)
│  └─ data-pipelines       # imports, nettoyage, analyses
└─ deploy/                 # docker-compose, unités systemd, scripts d'installation
```

Sur mobile, Hermes n'exécute pas le WASM nativement : la validation se fait via l'API (ou, plus tard, via un module natif généré par `uniffi`).

## Couche de persistance : une interface, plusieurs bases

Objectif : un point d'entrée unique, au milieu, qui cache le SQL réellement envoyé, avec un ORM par défaut et des requêtes réécrites à la main quand il faut optimiser.

- **Interface** : chaque agrégat a un trait de repository déclaré dans le domaine (`LessonRepository`, `TeacherRepository`…). L'application ne voit que ces traits.
- **« Classe abstraite »** : en Rust, une structure générique `SqlRepository<E>` + des méthodes par défaut sur les traits fournissent le CRUD commun à toutes les entités. Les repositories concrets n'écrivent que ce qui leur est propre.
- **ORM** : **SeaORM** (basé sur `sqlx`) couvre PostgreSQL, MySQL, MariaDB et SQLite avec le même code et les mêmes migrations (`sea-orm-migration`, types portables uniquement).
- **Requêtes optimisées** : un `QueryCatalog` de requêtes nommées (par exemple `teacher_load_by_week`), avec une variante par dialecte quand c'est utile et repli sur l'ORM sinon. Le repository choisit la variante selon le backend détecté ; l'appelant ne voit jamais de SQL. Chaque requête manuelle a un test qui compare son résultat à la version ORM.
- **Autres bases** : SQL Server et Oracle ne sont pas couverts par SeaORM open source ; prévoir un adaptateur dédié derrière les mêmes traits si un client l'exige (à vérifier au moment voulu).

```rust
// edt-domain : l'interface
#[async_trait]
pub trait LessonRepository: Send + Sync {
    async fn by_class(&self, class: ClassId) -> Result<Vec<Lesson>>;
    async fn save_all(&self, lessons: &[Lesson]) -> Result<()>;
}

// edt-persistence : le socle commun
pub struct SqlRepository<E: EntityTrait> {
    db: DatabaseConnection,
    queries: Arc<QueryCatalog>, // requêtes optimisées par dialecte
    _entity: PhantomData<E>,
}
```

Côté Python, le tier data suit le même principe avec SQLAlchemy 2 (repositories + requêtes nommées par dialecte).

## Cache Redis (optionnel)

Un trait `Cache` avec trois implémentations choisies par configuration : **Redis** (serveur web multi-instance), **mémoire** avec `moka` (une seule instance, desktop) et **désactivé**. Stratégie *cache-aside* sur les lectures fréquentes : emplois du temps publiés, calendrier, référentiels. Invalidation par événements de domaine (nouvelle version validée → purge des clés de l'école). Sans Redis, tout fonctionne : la file de jobs reste dans la base.

## Déploiement : Docker ou installation directe

**Avec Docker** : `docker compose` lance `api` (sert aussi le web), `worker`, `ai-service`, `postgres` et, en option via un profil Compose, `redis`.

**Sans Docker, en production** :

- Binaires Rust compilés en statique (cible musl sous Linux) : `edt-api` et `edt-worker`, lancés par des unités systemd (ou un service Windows).
- Service Python installé avec `uv` (environnement figé par `uv.lock`) et lancé par uvicorn sous systemd.
- Base au choix : PostgreSQL/MySQL existant de l'école, ou **SQLite** pour une petite structure, sans aucun serveur à installer.
- Même fichier de configuration TOML surchargé par variables d'environnement dans les deux modes : rien ne change dans le code entre Docker et installation directe.

## Tier IA et data engineering en Python

Le solveur, le domaine et la persistance restent en Rust. Python porte l'assistant IA et les traitements de données, dans deux services qui parlent au backend Rust par API.

**`ai-service` (FastAPI)** expose quatre outils typés au LLM :

1. **`propose_constraint`** : « Mme Benani ne travaille pas le mercredi après-midi » → `TeacherUnavailable { … }`. Les modèles Pydantic sont générés depuis le JSON Schema du DSL Rust (`datamodel-code-generator`), donc un seul contrat. La contrainte est montrée à l'utilisateur et enregistrée seulement après confirmation.
2. **`explain_conflict`** : reçoit le noyau de contraintes incompatibles renvoyé par le solveur Rust et l'explique en français ou en arabe.
3. **`suggest_substitutes`** : présente et justifie les k meilleures options calculées par `edt-repair`, puis rédige les notifications.
4. **`run_what_if`** : demande au backend Rust de résoudre un scénario modifié et résume les écarts.

**`data-pipelines`** : import des fichiers Excel des écoles, nettoyage, contrôles de cohérence, statistiques (volumes réellement dispensés, charge des enseignants, taux de remplacement).

**Optimisations** :

- **Polars** (mode lazy) et **DuckDB** plutôt que pandas pour les traitements et les analyses.
- Le validateur Rust est exposé en module Python via **PyO3 / maturin** : les contraintes proposées par le LLM sont vérifiées localement, sans aller-retour réseau.
- Code asynchrone de bout en bout (`httpx`, uvicorn), mise en cache des réponses LLM identiques, sorties structurées validées par Pydantic.
- Dépendances gérées avec `uv` pour des installations rapides et reproductibles.

**Garde-fous** : aucune donnée de santé envoyée au LLM (une absence n'est qu'une indisponibilité anonyme), journal de toutes les contraintes d'origine IA, et bascule possible vers un modèle local si l'école l'exige (loi 09-08).

## Paramètres marocains à charger comme données

Toutes ces valeurs vivent dans une table `LegalRule` versionnée par date d'effet, jamais dans le code.

| Clé | Valeur actuelle | Source |
| --- | --- | --- |
| Congé de maternité | 14 semaines | Code du travail, art. 152 |
| Congé de naissance (privé) | 3 jours dans le mois suivant la naissance | art. 269 |
| Durée du travail | 44 h/semaine ou 2 288 h/an, 10 h/jour max | art. 184 |
| Repos hebdomadaire | ≥ 24 h | art. 205–206 |
| Calendrier 2026-2027 | Rentrée 7 sept. 2026 ; coupures 18–25 oct., 6–13 déc., 24–31 janv., 21–28 mars, 9–16 mai | Décision MENPS 047.26 (importer le PDF officiel) |
| Fêtes hégiriennes | Stockées « provisoires » (±1 jour), puis confirmées → replanification automatique | Ministère des Habous |
| Enseignant du public autorisé | 8 h/sem max dans le privé, ≥ 1 h d'écart, 6 h/jour cumulées | Note ministérielle 24-225 |
| Enseignants permanents | ≥ 80 % | Loi 06-00 |

La réforme annoncée « 16 semaines / 5 jours » n'est pas confirmée officiellement. Les grilles horaires du collège et du lycée sont à obtenir auprès de l'AREF.

## Feuille de route

| Phase | Durée indicative | Livrable |
| --- | --- | --- |
| 0. Cadrage et squelette | 3–4 semaines | Monorepo (Cargo + pnpm + uv) ; couches vides reliées de bout en bout ; `edt-domain`, `edt-persistence` testés sur PostgreSQL et SQLite ; Docker Compose et installation sans Docker ; données réelles anonymisées |
| 1. MVP web hebdomadaire | 8–10 semaines | Backend CP-SAT + validateur (natif et WASM) ; API axum ; web React MVVM ; exports ; comparaison avec FET |
| 1 bis. Benchmark moteurs | 2 semaines, en parallèle | Mêmes instances sur Pumpkin et SolverForge ; choix du moteur par défaut |
| 2. Annuel | 6–8 semaines | `edt-calendar` ; compteurs de volume ; `edt-repair` ; versionnage et diff ; cache Redis optionnel |
| 3. Tier Python | 6 semaines | `ai-service` (DSL, conflits, remplacements, what-if) ; `data-pipelines` d'import |
| 4. Desktop | 6–8 semaines | App Slint en modes autonome (SQLite) et connecté ; paquets Windows, macOS, Linux |
| 5. Mobile | 6–8 semaines | App React Native réutilisant `core`, `api-client` et `viewmodels` ; consultation, absences, notifications |
| 6. Version complète | continu | LNS maison ; multi-campus ; double calendrier MEN/AEFE ; portail enseignants et parents |

## Risques et points ouverts

- **Intégration CP-SAT** : le crate `cp_sat` est peu maintenu. Prévoir de générer soi-même le `CpModelProto` et de garder un plan B 100 % Rust (Pumpkin).
- **Maturité de SolverForge et de Pumpkin** : à valider par benchmark avant d'en faire le moteur par défaut.
- **Portabilité SQL** : des migrations ou requêtes spécifiques à PostgreSQL casseraient SQLite. CI qui fait tourner toute la suite de tests sur chaque base supportée.
- **Licence Slint** : vérifier que la licence libre de droits couvre la distribution commerciale prévue. La licence *Royalty-free* 2.0 couvre les applications desktop à condition d'afficher l'attribution Slint (widget `AboutSlint` ou mention sur le site) ; sinon GPLv3 ou licence commerciale. L'application ne l'affiche pas encore : décision à prendre avant la première distribution.
- **Trois langages (Rust, TypeScript, Python)** : le coût de maintenance est réel ; les contrats générés (OpenAPI, JSON Schema) sont indispensables pour éviter les divergences.
- **Grilles horaires officielles** introuvables en source primaire pour le collège et le lycée.
- **Réformes du Code du travail** possibles : d'où la table de règles datée.
- **Licence FET (AGPL)** : uniquement comme outil de comparaison externe.
- **Authentification des enseignants** : l'application mobile (phase 5) identifie l'enseignant par le nom choisi dans « Profil », sans mot de passe. Toute personne qui joint l'API peut consulter la semaine d'un enseignant ou répondre à sa place. À traiter (comptes, jetons, rôles direction/enseignant) avant un usage hors du réseau de l'école.
- **Notifications** : locales, appli ouverte uniquement (pas de service de push). Des notifications appli fermée demandent Expo Push ou FCM/APNs, donc l'envoi de données hors de l'école : décision à prendre.
- **Données sensibles** (absences, grossesses) : minimisation, contrôle d'accès, déclaration CNDP.
