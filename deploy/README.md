# Déploiement

Le même binaire et le même fichier de configuration (`config/edt.example.toml`,
surchargé par les variables `EDT_*`) servent dans les deux modes.

## Avec Docker

L'image (`Dockerfile` à la racine) contient l'API, l'application web et le
solveur CP-SAT (OR-Tools). Construction multi-étapes : validateur WASM →
build React → binaire Rust → environnement Python du solveur.

```sh
docker compose up -d --build                     # api + postgres, http://localhost:8080
docker compose run --rm api seed-demo            # école de démo (vide la base)
EDT_CACHE=redis://redis:6379 docker compose --profile cache up -d   # + cache Redis
```

Sans Redis, l'API garde un cache en mémoire (`EDT_CACHE=memory`, défaut) ;
`EDT_CACHE=off` le désactive. Si Redis est injoignable au démarrage, l'API
le signale dans le journal et repasse en mémoire.

MySQL 8.4 au lieu de PostgreSQL :

```sh
docker compose -f docker-compose.yml -f docker-compose.mysql.yml up -d --build
docker compose -f docker-compose.yml -f docker-compose.mysql.yml run --rm api seed-demo
```

(le conteneur PostgreSQL démarre aussi mais n'est pas utilisé.)

Vérification manuelle :

1. `curl http://localhost:8080/health` → `{"status":"ok","solver":"cpsat","cache":"memory","assistant":false}`
   (`"greedy"` signifie que le solveur CP-SAT n'a pas été trouvé dans l'image ;
   `"redis"` avec le profil `cache`) ;
2. ouvrir http://localhost:8080, écran « Semaine type », bouton « Générer » :
   135 séances, 0 violation ;
3. épingler une séance, la déplacer, valider la version, exporter le CSV ;
4. écran « Calendrier annuel » : frise, volumes (cible, planifié, écart, cause),
   « Ajouter un jour exceptionnel », confirmation d'une fête ;
5. écran « Absences et remplacements » : M. Tazi → « Tout affecter » ;
   Mme Chraibi (14 semaines) → « Créer la période et re-résoudre », relire
   le diff, « Valider la version » ; le volume d'arabe ne perd plus d'heures ;
6. écran « Versions » : liste et diff de chaque version.

7. écran « Contraintes » : « Et sans ? » sur une contrainte, puis « Fermer ».

Assistant IA (profil `ai`, image `python/ai-service/Dockerfile`) :

```sh
ANTHROPIC_API_KEY=... EDT_AI_SERVICE_URL=http://ai-service:8090   docker compose --profile ai up -d --build
```

La clé reste dans l'environnement (jamais dans l'image). `/health` indique
alors `"assistant":true` ; dans « Semaine type », écrire « Mme Benani ne peut
pas enseigner le mercredi après-midi », « Proposer », puis « Confirmer » ou
« Rejeter ». Le service IA ne lit pas la base : seule l'API l'appelle, il n'a
pas besoin d'être exposé. `EDT_AI_MODEL` change le modèle (défaut
`claude-opus-5-5`).

Secours : si Claude ne répond pas (pas d'identifiant, limite de débit,
surcharge, panne, délai dépassé), le service essaie Groq puis Ollama.
Chaque modèle est réessayé sur les erreurs passagères (429, 5xx, réseau,
délai) avec attente exponentielle et respect de `retry-after`, le tout en
moins de `EDT_AI_DEADLINE_S` (110 s, sous `ai_timeout_s` de l'API).

| Variable | Rôle |
| --- | --- |
| `GROQ_API_KEY` | active Groq (`EDT_AI_GROQ_MODEL`, défaut `openai/gpt-oss-120b`) |
| `EDT_AI_OLLAMA_MODEL` | active Ollama avec ce modèle local (ex. `qwen3:8b`) ; `EDT_AI_OLLAMA_URL` (défaut `http://127.0.0.1:11434`, `host.docker.internal` dans compose) |
| `EDT_AI_PROVIDERS` | ordre et choix, défaut `claude,groq,ollama` (ex. `ollama` seul pour rester hors ligne) |
| `EDT_AI_CLAUDE_TIMEOUT_S`, `EDT_AI_GROQ_TIMEOUT_S`, `EDT_AI_OLLAMA_TIMEOUT_S` | délai d'un appel (60, 30, 60 s) |

Groq est un service externe : les faits envoyés sont les mêmes qu'à Claude
(jamais le motif d'absence). Ollama garde tout sur la machine, mais un
modèle local sur CPU peut être trop lent pour le délai (prévoir un GPU).

Variables utiles : `EDT_DB_PASSWORD`, `EDT_PORT` (défaut 8080), `EDT_LOG`,
`EDT_DATABASE_URL` (base externe), `EDT_CACHE`, `EDT_AI_SERVICE_URL`,
`ANTHROPIC_API_KEY`, `GROQ_API_KEY`, `EDT_AI_OLLAMA_MODEL`.

Mise à jour d'une base existante : la migration `m0003_annual` (périodes,
absences, remplacements, calendrier stocké) s'applique au démarrage
(`auto_migrate`) ou avec `edt-api migrate`. Le calendrier 2026-2027 est
enregistré en base au premier accès.

## Sans Docker

Linux (binaire statique ; pour CP-SAT, installer aussi `python/cpsat-runner` avec `uv sync`
et renseigner `cpsat_runner_dir`, sinon le solveur glouton est utilisé) :

```sh
rustup target add x86_64-unknown-linux-musl
cargo build --release -p edt-api --target x86_64-unknown-linux-musl
sudo useradd --system edt && sudo mkdir -p /etc/edt /var/lib/edt && sudo chown edt /var/lib/edt
sudo cp target/x86_64-unknown-linux-musl/release/edt-api /usr/local/bin/
sudo cp config/edt.example.toml /etc/edt/edt.toml   # puis éditer database_url
sudo cp deploy/systemd/edt-api.service /etc/systemd/system/
sudo systemctl enable --now edt-api
```

Windows : `cargo build --release -p edt-api`, puis enregistrer
`edt-api.exe serve` comme service (par ex. avec `nssm` ou `sc.exe`).

Assistant IA sans Docker : `cd python/ai-service && uv sync --no-dev`, puis
lancer `uv run ai-service` comme service (`EDT_AI_BIND`, défaut
`127.0.0.1:8090`, avec `ANTHROPIC_API_KEY` dans son environnement) et
renseigner `ai_service_url` dans `edt.toml`.

Petite école : `database_url = "sqlite://edt.sqlite?mode=rwc"`, aucun serveur de
base à installer.

## Commandes

| Commande | Effet |
| --- | --- |
| `edt-api serve` | Applique les migrations (si `auto_migrate`) puis sert l'API |
| `edt-api migrate` | Applique les migrations et s'arrête |
| `edt-api seed-demo` | **Vide la base** et charge les données de démonstration |
| `edt-api openapi` | Écrit le document OpenAPI sur la sortie standard |
