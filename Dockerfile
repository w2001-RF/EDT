# syntax=docker/dockerfile:1
# École Plus EDT: API + web app + CP-SAT runner in one image.
#   docker build -t edt .
#   docker compose up -d            (with PostgreSQL, see docker-compose.yml)
# Stages: wasm (Rust validator -> WebAssembly), web (React build),
#         api (Rust release binary), cpsat (Python venv with OR-Tools), runtime.

ARG RUST_IMAGE=rust:1-bookworm
ARG PYTHON_IMAGE=python:3.13-slim-bookworm
ARG NODE_IMAGE=node:24-bookworm-slim

# ---------- WebAssembly validator (shared with the browser) ----------
FROM ${RUST_IMAGE} AS wasm
RUN rustup target add wasm32-unknown-unknown \
 && cargo install wasm-bindgen-cli --version 0.2.130 --locked
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build -p edt-validator-wasm --release --target wasm32-unknown-unknown \
 && wasm-bindgen target/wasm32-unknown-unknown/release/edt_validator_wasm.wasm \
      --target web --out-dir /pkg

# ---------- Web app (React + Vite) ----------
FROM ${NODE_IMAGE} AS web
RUN npm install -g pnpm@12.25.1
WORKDIR /src
COPY . .
COPY --from=wasm /pkg packages/validator-wasm/pkg
RUN pnpm install --frozen-lockfile \
 && pnpm --filter @edt/web build

# ---------- API binary ----------
FROM ${RUST_IMAGE} AS api
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release -p edt-api \
 && cp target/release/edt-api /edt-api

# ---------- CP-SAT runner (OR-Tools) ----------
# Same Python image as the runtime, so the venv's interpreter links stay valid.
FROM ${PYTHON_IMAGE} AS cpsat
COPY --from=ghcr.io/astral-sh/uv:latest /uv /usr/local/bin/uv
ENV UV_LINK_MODE=copy UV_PYTHON_DOWNLOADS=never UV_COMPILE_BYTECODE=1
WORKDIR /opt/cpsat-runner
COPY python/cpsat-runner/ ./
RUN rm -rf .venv && uv sync --locked --no-dev --no-editable

# ---------- Runtime ----------
FROM ${PYTHON_IMAGE}
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 edt
COPY --from=api /edt-api /usr/local/bin/edt-api
COPY --from=cpsat /opt/cpsat-runner/.venv /opt/cpsat-runner/.venv
COPY --from=web /src/apps/web/dist /opt/edt/web
USER edt
WORKDIR /var/lib/edt
ENV EDT_BIND=0.0.0.0:8080 \
    EDT_WEB_DIR=/opt/edt/web \
    EDT_SOLVER=cpsat \
    EDT_CPSAT_RUNNER_DIR=/opt/cpsat-runner
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s --start-period=20s \
  CMD curl -fsS http://127.0.0.1:8080/health || exit 1
ENTRYPOINT ["edt-api"]
CMD ["serve"]
