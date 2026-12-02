# Déploiement

Le même binaire et le même fichier de configuration (`config/edt.example.toml`,
surchargé par les variables `EDT_*`) servent dans les deux modes.

## Avec Docker

```sh
docker compose -f deploy/docker-compose.yml up -d            # api + postgres
docker compose -f deploy/docker-compose.yml --profile cache up -d   # + redis
docker compose -f deploy/docker-compose.yml run --rm api seed-demo  # données de démo
```

## Sans Docker

Linux (binaire statique) :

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
