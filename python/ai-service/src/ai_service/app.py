"""HTTP surface of the AI service, called by the Rust API only.

`POST /v1/<tool>` takes the facts prepared by the engine and returns a typed
answer. Errors: 503 when the LLM cannot be reached (the engine shows
"assistant indisponible"), 502 when it gave no usable answer.
"""

from __future__ import annotations

import os
from collections.abc import Awaitable, Callable
from typing import TypeVar

import anthropic
import httpx2
from fastapi import FastAPI, HTTPException
from pydantic import BaseModel

from . import tools
from .contract import (
    ConflictFacts,
    ConstraintDraft,
    ConstraintQuestion,
    CoverFacts,
    Explanation,
    SubstituteAdvice,
    WhatIfFacts,
    WhatIfSummary,
)
from .llm import (
    CachedLlm,
    ClaudeLlm,
    FallbackLlm,
    GroqLlm,
    Llm,
    LlmError,
    LlmUnavailable,
    OllamaLlm,
    Retry,
)

R = TypeVar("R", bound=BaseModel)


async def _run(call: Callable[[], Awaitable[R]]) -> R:
    try:
        return await call()
    except LlmUnavailable as e:
        raise HTTPException(status_code=503, detail=f"LLM indisponible : {e}") from e
    except LlmError as e:
        raise HTTPException(status_code=502, detail=str(e)) from e


def create_app(llm: Llm, model: str = "") -> FastAPI:
    app = FastAPI(
        title="EDT AI service",
        description="propose_constraint, explain_conflict, suggest_substitutes, run_what_if",
        version="0.1.0",
    )

    @app.get("/health")
    async def health() -> dict[str, str]:
        return {"status": "ok", "model": model}

    @app.post("/v1/propose-constraint", response_model=ConstraintDraft, response_model_by_alias=True)
    async def propose(q: ConstraintQuestion) -> ConstraintDraft:
        return await _run(lambda: tools.propose_constraint(llm, q))

    @app.post("/v1/explain-conflict", response_model=Explanation)
    async def explain(f: ConflictFacts) -> Explanation:
        return await _run(lambda: tools.explain_conflict(llm, f))

    @app.post("/v1/suggest-substitutes", response_model=SubstituteAdvice)
    async def substitutes(f: CoverFacts) -> SubstituteAdvice:
        return await _run(lambda: tools.suggest_substitutes(llm, f))

    @app.post("/v1/summarize-what-if", response_model=WhatIfSummary)
    async def what_if(f: WhatIfFacts) -> WhatIfSummary:
        return await _run(lambda: tools.summarize_what_if(llm, f))

    return app


def models_from_env(env: dict[str, str] | None = None) -> list[tuple[Llm, float]]:
    """The models to ask, in order, each with the timeout of one call.

    Claude always comes first (`ANTHROPIC_API_KEY` or an `ant auth login`
    profile; without either it is skipped at once). Groq is added when
    `GROQ_API_KEY` is set, Ollama when `EDT_AI_OLLAMA_MODEL` names a local
    model. `EDT_AI_PROVIDERS` (e.g. `groq,ollama`) chooses and orders them.
    """
    env = dict(os.environ) if env is None else env
    wanted = [p.strip() for p in env.get("EDT_AI_PROVIDERS", "claude,groq,ollama").split(",")]
    models: list[tuple[Llm, float]] = []
    for provider in filter(None, wanted):
        if provider == "claude":
            # Retries are done by FallbackLlm, which can then move on; the
            # httpx clients have no timeout of their own: FallbackLlm sets it per call.
            client = anthropic.AsyncAnthropic(max_retries=0)
            models.append((ClaudeLlm(client=client, model=env.get("EDT_AI_MODEL", "claude-opus-5-5")),
                           float(env.get("EDT_AI_CLAUDE_TIMEOUT_S", "60"))))
        elif provider == "groq":
            if key := env.get("GROQ_API_KEY"):
                models.append((GroqLlm(client=httpx2.AsyncClient(timeout=None), api_key=key,
                                       model=env.get("EDT_AI_GROQ_MODEL", "openai/gpt-oss-120b")),
                               float(env.get("EDT_AI_GROQ_TIMEOUT_S", "30"))))
        elif provider == "ollama":
            if model := env.get("EDT_AI_OLLAMA_MODEL"):
                models.append((OllamaLlm(client=httpx2.AsyncClient(timeout=None), model=model,
                                         base_url=env.get("EDT_AI_OLLAMA_URL", "http://127.0.0.1:11434")),
                               float(env.get("EDT_AI_OLLAMA_TIMEOUT_S", "60"))))
        else:
            raise ValueError(f"EDT_AI_PROVIDERS : fournisseur inconnu « {provider} »")
    if not models:
        raise ValueError("EDT_AI_PROVIDERS : aucun modèle utilisable")
    return models


def app_from_env() -> FastAPI:
    """Production app: Claude, then Groq and Ollama when configured, with
    retries, and a cache in front."""
    chain = FallbackLlm(
        models_from_env(),
        Retry(deadline_s=float(os.environ.get("EDT_AI_DEADLINE_S", "110"))),
    )
    llm = CachedLlm(
        chain,
        max_entries=int(os.environ.get("EDT_AI_CACHE_ENTRIES", "256")),
        ttl_s=float(os.environ.get("EDT_AI_CACHE_TTL_S", "3600")),
    )
    return create_app(llm, chain.name)
