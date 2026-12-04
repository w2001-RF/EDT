"""The LLM behind the tools: Claude through the Anthropic SDK, with a cache.

Every call asks for a structured answer validated by a Pydantic model of the
contract (generated from the Rust OpenAPI document), so the service never
returns free text where the engine expects data.
"""

from __future__ import annotations

import hashlib
import json
import logging
import time
from collections import OrderedDict
from dataclasses import dataclass
from typing import Literal, Protocol, TypeVar

import anthropic
from pydantic import BaseModel, ValidationError

log = logging.getLogger(__name__)

T = TypeVar("T", bound=BaseModel)
Effort = Literal["low", "medium", "high", "xhigh", "max"]


class LlmError(Exception):
    """The model gave no usable answer (refusal, truncated or invalid output)."""


class LlmUnavailable(Exception):
    """The model cannot be reached: no credentials, network, rate limit, outage."""


class Llm(Protocol):
    async def structured(
        self, *, system: str, prompt: str, output: type[T], effort: Effort
    ) -> T: ...


@dataclass
class ClaudeLlm:
    """Claude with structured output (`output_config.format`).

    The stop reason is checked before the answer is parsed: a refusal or a
    truncated answer is reported as such, not as invalid JSON.
    """

    client: anthropic.AsyncAnthropic
    model: str = "claude-opus-5-5"
    max_tokens: int = 16000

    async def structured(
        self, *, system: str, prompt: str, output: type[T], effort: Effort
    ) -> T:
        try:
            response = await self.client.beta.messages.create(
                model=self.model,
                max_tokens=self.max_tokens,
                system=system,
                messages=[{"role": "user", "content": prompt}],
                output_config={
                    "effort": effort,
                    "format": {
                        "type": "json_schema",
                        # Pydantic's schema made acceptable to the API
                        # (oneOf -> anyOf, unsupported bounds removed; the
                        # model validation below still checks them).
                        "schema": anthropic.transform_schema(output),
                    },
                },
                thinking={"type": "adaptive"},
                # On a policy decline, the API retries on its default
                # fallback model within the same call.
                betas=["server-side-fallback-2026-07-01"],
                fallbacks="default",
            )
        except (
            anthropic.AuthenticationError,
            anthropic.PermissionDeniedError,
            anthropic.RateLimitError,
            anthropic.APIConnectionError,
            anthropic.CredentialsError,
        ) as e:
            raise LlmUnavailable(f"{type(e).__name__}: {e}") from e
        except anthropic.APIStatusError as e:
            if e.status_code >= 500:
                raise LlmUnavailable(f"API {e.status_code}: {e.message}") from e
            raise LlmError(f"API {e.status_code}: {e.message}") from e
        except TypeError as e:
            # The SDK raises a plain TypeError when no credentials are set.
            if "authentication method" not in str(e):
                raise
            raise LlmUnavailable(
                "aucun identifiant Claude : lancez `ant auth login` ou définissez "
                "ANTHROPIC_API_KEY pour le service IA"
            ) from e

        if response.stop_reason == "refusal":
            category = response.stop_details.category if response.stop_details else None
            raise LlmError(f"le modèle a refusé de répondre ({category})")
        if response.stop_reason == "max_tokens":
            raise LlmError("réponse tronquée (max_tokens)")
        text = next((b.text for b in response.content if b.type == "text"), None)
        if text is None:
            raise LlmError("réponse sans sortie structurée")
        try:
            parsed = output.model_validate_json(text)
        except ValidationError as e:
            raise LlmError(f"sortie non conforme au contrat : {e}") from e
        log.info(
            "llm call",
            extra={
                "model": response.model,
                "input_tokens": response.usage.input_tokens,
                "output_tokens": response.usage.output_tokens,
            },
        )
        return parsed


class CachedLlm:
    """Identical questions get the identical answer without a new call.

    Keyed on everything sent to the model; bounded in size and age. Only
    successful answers are kept.
    """

    def __init__(self, inner: Llm, max_entries: int = 256, ttl_s: float = 3600.0):
        self.inner = inner
        self.max_entries = max_entries
        self.ttl_s = ttl_s
        self._entries: OrderedDict[str, tuple[float, str]] = OrderedDict()
        self.hits = 0

    @staticmethod
    def _key(system: str, prompt: str, output: type[BaseModel], effort: str) -> str:
        schema = json.dumps(output.model_json_schema(), sort_keys=True)
        raw = "\x1f".join([system, prompt, output.__name__, schema, effort])
        return hashlib.sha256(raw.encode()).hexdigest()

    async def structured(
        self, *, system: str, prompt: str, output: type[T], effort: Effort
    ) -> T:
        key = self._key(system, prompt, output, effort)
        now = time.monotonic()
        cached = self._entries.get(key)
        if cached and now - cached[0] < self.ttl_s:
            self._entries.move_to_end(key)
            self.hits += 1
            return output.model_validate_json(cached[1])
        answer = await self.inner.structured(
            system=system, prompt=prompt, output=output, effort=effort
        )
        self._entries[key] = (now, answer.model_dump_json(by_alias=True))
        self._entries.move_to_end(key)
        while len(self._entries) > self.max_entries:
            self._entries.popitem(last=False)
        return answer
