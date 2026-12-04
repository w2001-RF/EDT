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
from .llm import CachedLlm, ClaudeLlm, Llm, LlmError, LlmUnavailable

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


def app_from_env() -> FastAPI:
    """Production app. Credentials come from the environment
    (`ANTHROPIC_API_KEY`, or an `ant auth login` profile)."""
    model = os.environ.get("EDT_AI_MODEL", "claude-opus-5-5")
    llm = CachedLlm(
        ClaudeLlm(client=anthropic.AsyncAnthropic(), model=model),
        max_entries=int(os.environ.get("EDT_AI_CACHE_ENTRIES", "256")),
        ttl_s=float(os.environ.get("EDT_AI_CACHE_TTL_S", "3600")),
    )
    return create_app(llm, model)
