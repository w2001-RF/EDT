"""The LLM behind the tools: Claude first, then Groq and Ollama as fallbacks,
with retries and a cache.

Every call asks for a structured answer validated by a Pydantic model of the
contract (generated from the Rust OpenAPI document), so the service never
returns free text where the engine expects data, whichever model answered.
"""

from __future__ import annotations

import asyncio
import hashlib
import json
import logging
import random
import time
from collections import OrderedDict
from collections.abc import Awaitable, Callable
from dataclasses import dataclass, field
from typing import Literal, Protocol, TypeVar

import anthropic
import httpx2
from pydantic import BaseModel, ValidationError

log = logging.getLogger(__name__)

T = TypeVar("T", bound=BaseModel)
Effort = Literal["low", "medium", "high", "xhigh", "max"]


class LlmError(Exception):
    """The model gave no usable answer (refusal, truncated or invalid output)."""


class LlmUnavailable(Exception):
    """The model cannot be reached: no credentials, network, rate limit, outage.

    `retryable`: worth asking the same model again (rate limit, overload,
    5xx, network, timeout); `retry_after`: the wait the server asked for.
    """

    def __init__(self, message: str, *, retryable: bool = False,
                 retry_after: float | None = None):
        super().__init__(message)
        self.retryable = retryable
        self.retry_after = retry_after


RETRYABLE_STATUS = {408, 429, 500, 502, 503, 504, 529}


def _retry_after(headers: httpx2.Headers | None) -> float | None:
    """Seconds from a `retry-after` header (delta form only)."""
    try:
        value = float(headers.get("retry-after", "")) if headers is not None else None
    except ValueError:
        return None
    return value if value is not None and value >= 0 else None


def _status_failure(provider: str, status: int, headers: httpx2.Headers | None,
                    message: str) -> Exception:
    """The error for a non-2xx answer: unavailable (maybe retryable) or error."""
    text = f"{provider} {status}: {message}"
    if status in RETRYABLE_STATUS:
        return LlmUnavailable(text, retryable=True, retry_after=_retry_after(headers))
    if status in (401, 403):
        return LlmUnavailable(text)
    return LlmError(text)


class Llm(Protocol):
    name: str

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

    @property
    def name(self) -> str:
        return f"claude:{self.model}"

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
        except anthropic.APIConnectionError as e:  # network errors and timeouts
            raise LlmUnavailable(f"Claude: {type(e).__name__}: {e}", retryable=True) from e
        except anthropic.CredentialsError as e:
            raise LlmUnavailable(f"Claude: {type(e).__name__}: {e}") from e
        except anthropic.APIStatusError as e:
            raise _status_failure("Claude", e.status_code, e.response.headers, e.message) from e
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
                "provider": "claude",
                "model": response.model,
                "input_tokens": response.usage.input_tokens,
                "output_tokens": response.usage.output_tokens,
            },
        )
        return parsed


JSON_ONLY = (
    "\n\nRéponds uniquement par un objet JSON conforme à ce schéma, sans texte autour :\n"
)


def _json_instructions(system: str, output: type[BaseModel]) -> str:
    """System prompt for models whose JSON mode is best effort: the schema is
    also given in words. The answer is still validated against the model."""
    return system + JSON_ONLY + json.dumps(output.model_json_schema(), ensure_ascii=False)


def _parse(provider: str, text: str | None, output: type[T]) -> T:
    if not text:
        raise LlmError(f"{provider} : réponse vide")
    try:
        return output.model_validate_json(text)
    except ValidationError as e:
        raise LlmError(f"{provider} : sortie non conforme au contrat : {e}") from e


async def _post(provider: str, client: httpx2.AsyncClient, url: str, body: dict,
                headers: dict[str, str] | None = None) -> dict:
    """POST returning the JSON answer, failures mapped to LlmUnavailable/LlmError."""
    try:
        response = await client.post(url, json=body, headers=headers)
    except httpx2.TransportError as e:  # connection refused, reset, timeouts
        raise LlmUnavailable(f"{provider}: {type(e).__name__}: {e}", retryable=True) from e
    if response.status_code >= 400:
        try:
            detail = response.json().get("error", response.text)
            if isinstance(detail, dict):
                detail = detail.get("message", detail)
        except ValueError:
            detail = response.text
        raise _status_failure(provider, response.status_code, response.headers, str(detail)[:300])
    try:
        return response.json()
    except ValueError as e:
        raise LlmError(f"{provider} : réponse illisible") from e


REASONING_EFFORT = {"low": "low", "medium": "medium", "high": "high", "xhigh": "high",
                    "max": "high"}


@dataclass
class GroqLlm:
    """Groq's OpenAI-compatible chat API, with JSON schema output.

    `reasoning_effort` is only sent to reasoning models (gpt-oss), which
    reject nothing else; other models ignore the effort.
    """

    client: httpx2.AsyncClient
    api_key: str
    model: str = "openai/gpt-oss-120b"
    base_url: str = "https://api.groq.com/openai/v1"
    max_tokens: int = 8000

    @property
    def name(self) -> str:
        return f"groq:{self.model}"

    async def structured(
        self, *, system: str, prompt: str, output: type[T], effort: Effort
    ) -> T:
        body: dict = {
            "model": self.model,
            "messages": [
                {"role": "system", "content": _json_instructions(system, output)},
                {"role": "user", "content": prompt},
            ],
            "max_completion_tokens": self.max_tokens,
            "response_format": {
                "type": "json_schema",
                "json_schema": {"name": output.__name__, "strict": False,
                                "schema": output.model_json_schema()},
            },
        }
        if "gpt-oss" in self.model:
            body["reasoning_effort"] = REASONING_EFFORT[effort]
        answer = await _post("Groq", self.client, f"{self.base_url}/chat/completions", body,
                             {"Authorization": f"Bearer {self.api_key}"})
        try:
            choice = answer["choices"][0]
        except (KeyError, IndexError, TypeError) as e:
            raise LlmError("Groq : réponse sans choix") from e
        if choice.get("finish_reason") == "length":
            raise LlmError("Groq : réponse tronquée (max_tokens)")
        parsed = _parse("Groq", (choice.get("message") or {}).get("content"), output)
        usage = answer.get("usage") or {}
        log.info("llm call", extra={"provider": "groq", "model": answer.get("model", self.model),
                                    "input_tokens": usage.get("prompt_tokens"),
                                    "output_tokens": usage.get("completion_tokens")})
        return parsed


@dataclass
class OllamaLlm:
    """A local model through Ollama's chat API (`format` = the JSON schema).

    Nothing leaves the machine: the last resort, and the choice for schools
    that keep the assistant offline.
    """

    client: httpx2.AsyncClient
    model: str
    base_url: str = "http://127.0.0.1:11434"

    @property
    def name(self) -> str:
        return f"ollama:{self.model}"

    async def structured(
        self, *, system: str, prompt: str, output: type[T], effort: Effort
    ) -> T:
        body = {
            "model": self.model,
            "messages": [
                {"role": "system", "content": _json_instructions(system, output)},
                {"role": "user", "content": prompt},
            ],
            "stream": False,
            "format": output.model_json_schema(),
            "options": {"temperature": 0},
        }
        answer = await _post("Ollama", self.client, f"{self.base_url.rstrip('/')}/api/chat", body)
        if answer.get("done_reason") == "length":
            raise LlmError("Ollama : réponse tronquée")
        parsed = _parse("Ollama", (answer.get("message") or {}).get("content"), output)
        log.info("llm call", extra={"provider": "ollama", "model": self.model,
                                    "input_tokens": answer.get("prompt_eval_count"),
                                    "output_tokens": answer.get("eval_count")})
        return parsed


@dataclass
class Retry:
    """Per-model retries: exponential backoff with full jitter, `retry-after`
    honoured; the whole chain fits in `deadline_s` (under the API's
    `ai_timeout_s`, 120 s by default)."""

    attempts: int = 3
    base_s: float = 0.5
    cap_s: float = 8.0
    deadline_s: float = 110.0

    def backoff(self, attempt: int, retry_after: float | None) -> float:
        if retry_after is not None:
            return retry_after
        return random.uniform(0, min(self.cap_s, self.base_s * 2**attempt))


@dataclass
class FallbackLlm:
    """Asks each model in order; the next one only when the previous gave up.

    A model is retried only on retryable failures (rate limit, overload,
    5xx, network, timeout). Missing credentials, a rejected request or an
    unusable answer move on at once. If every model failed, the error is
    `LlmUnavailable` when none could be reached (503 for the engine),
    `LlmError` otherwise (502).
    """

    models: list[tuple[Llm, float]]  # (model, timeout of one call in seconds)
    retry: Retry = field(default_factory=Retry)
    sleep: Callable[[float], Awaitable[None]] = asyncio.sleep
    clock: Callable[[], float] = time.monotonic

    @property
    def name(self) -> str:
        return " > ".join(m.name for m, _ in self.models)

    async def structured(
        self, *, system: str, prompt: str, output: type[T], effort: Effort
    ) -> T:
        end = self.clock() + self.retry.deadline_s
        failures: list[tuple[str, Exception]] = []
        for llm, timeout_s in self.models:
            for attempt in range(self.retry.attempts):
                left = end - self.clock()
                if left <= 0:
                    break
                try:
                    answer = await asyncio.wait_for(
                        llm.structured(system=system, prompt=prompt, output=output,
                                       effort=effort),
                        timeout=min(timeout_s, left),
                    )
                except TimeoutError:
                    error: Exception = LlmUnavailable(
                        f"{llm.name}: pas de réponse en {min(timeout_s, left):.0f} s",
                        retryable=True)
                except (LlmUnavailable, LlmError) as e:
                    error = e
                else:
                    if failures:
                        log.warning("llm fallback answered",
                                    extra={"model": llm.name, "after": len(failures)})
                    return answer
                failures.append((llm.name, error))
                log.warning("llm call failed",
                            extra={"model": llm.name, "attempt": attempt + 1,
                                   "error": type(error).__name__, "reason": str(error)[:300]})
                if not (isinstance(error, LlmUnavailable) and error.retryable):
                    break
                if attempt + 1 == self.retry.attempts:
                    break
                wait = self.retry.backoff(attempt, error.retry_after)
                if wait >= end - self.clock():
                    break  # the wait would eat the remaining time: next model
                await self.sleep(wait)
        if not failures:
            raise LlmUnavailable("aucun modèle configuré")
        summary = " ; ".join(f"{name} : {e}" for name, e in failures)
        if all(isinstance(e, LlmUnavailable) for _, e in failures):
            raise LlmUnavailable(summary)
        raise LlmError(summary)


class CachedLlm:
    """Identical questions get the identical answer without a new call.

    Keyed on everything sent to the model; bounded in size and age. Only
    successful answers are kept.
    """

    def __init__(self, inner: Llm, max_entries: int = 256, ttl_s: float = 3600.0):
        self.inner = inner
        self.name = inner.name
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
