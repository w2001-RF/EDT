# syntax=docker/dockerfile:1
# École Plus EDT: AI assistant service (FastAPI + Claude), stateless.
#   docker build -t edt-ai python/ai-service
# Credentials: ANTHROPIC_API_KEY in the environment (never baked into the image).
ARG PYTHON_IMAGE=python:3.13-slim-bookworm

FROM ${PYTHON_IMAGE} AS build
COPY --from=ghcr.io/astral-sh/uv:latest /uv /usr/local/bin/uv
ENV UV_LINK_MODE=copy UV_PYTHON_DOWNLOADS=never UV_COMPILE_BYTECODE=1
WORKDIR /opt/ai-service
COPY pyproject.toml uv.lock ./
RUN uv sync --locked --no-dev --no-install-project
COPY src/ src/
RUN uv sync --locked --no-dev --no-editable

FROM ${PYTHON_IMAGE}
RUN useradd --system --uid 10002 edt
COPY --from=build /opt/ai-service/.venv /opt/ai-service/.venv
ENV PATH=/opt/ai-service/.venv/bin:$PATH \
    EDT_AI_BIND=0.0.0.0:8090 \
    PYTHONUNBUFFERED=1
USER edt
EXPOSE 8090
HEALTHCHECK --interval=30s --timeout=3s \
  CMD python -c "import urllib.request; urllib.request.urlopen('http://127.0.0.1:8090/health')"
ENTRYPOINT ["ai-service"]
