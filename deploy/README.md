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
docker compose --profile cache up -d             # + redis
```

MySQL 8.4 au lieu de PostgreSQL :

```sh
docker compose -f docker-compose.yml -f docker-compose.mysql.yml up -d --build
docker compose -f docker-compose.yml -f docker-compose.mysql.yml run --rm api seed-demo
```

(le conteneur PostgreSQL démarre aussi mais n'est pas utilisé.)

Vérification manuelle :

1. `curl http://localhost:8080/health` → `{"status":"ok","solver":"cpsat"}`
   (`"greedy"` signifie que le solveur CP-SAT n'a pas été trouvé dans l'image) ;
2. ouvrir http://localhost:8080, écran « Semaine type », bouton « Générer » :
   135 séances, 0 violation ;
3. épingler une séance, la déplacer, valider la version, exporter le CSV ;
4. écran « Calendrier annuel » : frise et volumes.

Variables utiles : `EDT_DB_PASSWORD`, `EDT_PORT` (défaut 8080), `EDT_LOG`,
`EDT_DATABASE_URL` (base externe).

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

Petite école : `database_url = "sqlite://edt.sqlite?mode=rwc"`, aucun serveur de
base à installer.

## Commandes

| Commande | Effet |
| --- | --- |
| `edt-api serve` | Applique les migrations (si `auto_migrate`) puis sert l'API |
| `edt-api migrate` | Applique les migrations et s'arrête |
| `edt-api seed-demo` | **Vide la base** et charge les données de démonstration |
| `edt-api openapi` | Écrit le document OpenAPI sur la sortie standard |
