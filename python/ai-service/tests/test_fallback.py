"""Retries and fallback (Claude > Groq > Ollama) with mocked transports:
which failures are retried, in what order models are asked, when it stops."""

import asyncio
import json

import anthropic
import httpx2
import pytest

from ai_service.app import models_from_env
from ai_service.contract import WhatIfSummary
from ai_service.llm import (
    ClaudeLlm,
    FallbackLlm,
    GroqLlm,
    LlmError,
    LlmUnavailable,
    OllamaLlm,
    Retry,
)

ANSWER = json.dumps({"text": "ok"})


def claude(handler) -> ClaudeLlm:
    client = anthropic.AsyncAnthropic(
        api_key="test-key", max_retries=0,
        http_client=anthropic.DefaultAsyncHttpxClient(transport=httpx2.MockTransport(handler)),
    )
    return ClaudeLlm(client=client)


def groq(handler, model="openai/gpt-oss-120b") -> GroqLlm:
    return GroqLlm(client=httpx2.AsyncClient(transport=httpx2.MockTransport(handler)),
                   api_key="gsk-test", model=model)


def ollama(handler) -> OllamaLlm:
    return OllamaLlm(client=httpx2.AsyncClient(transport=httpx2.MockTransport(handler)),
                     model="qwen3.5:4b")


def groq_ok(request):
    return httpx2.Response(200, json={
        "model": "openai/gpt-oss-120b",
        "choices": [{"message": {"content": ANSWER}, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 10, "completion_tokens": 3},
    })


def ollama_ok(request):
    return httpx2.Response(200, json={"message": {"content": ANSWER}, "done_reason": "stop"})


def claude_error(status, kind, headers=None):
    body = {"type": "error", "error": {"type": kind, "message": kind}}
    return lambda r: httpx2.Response(status, json=body, headers=headers or {})


class Recorder:
    """Counts the requests of each transport, then answers with `handler`."""

    def __init__(self, handler):
        self.handler = handler
        self.calls = 0

    def __call__(self, request):
        self.calls += 1
        return self.handler(request)


class Chain:
    """FallbackLlm with recorded sleeps instead of real ones."""

    def __init__(self, *models, attempts=3, deadline_s=110.0, timeout_s=30.0):
        self.sleeps: list[float] = []

        async def sleep(s):
            self.sleeps.append(s)

        self.llm = FallbackLlm([(m, timeout_s) for m in models],
                               Retry(attempts=attempts, deadline_s=deadline_s), sleep=sleep)

    def ask(self):
        return asyncio.run(self.llm.structured(system="s", prompt="p", output=WhatIfSummary,
                                               effort="low"))


def test_rate_limit_is_retried_then_falls_back_to_groq():
    c = Recorder(claude_error(429, "rate_limit_error", {"retry-after": "2"}))
    g = Recorder(groq_ok)
    chain = Chain(claude(c), groq(g))
    assert chain.ask().text == "ok"
    assert (c.calls, g.calls) == (3, 1)
    assert chain.sleeps == [2.0, 2.0], "retry-after is honoured"


@pytest.mark.parametrize("status,kind", [(500, "api_error"), (529, "overloaded_error"),
                                         (503, "api_error")])
def test_server_errors_are_retried_and_recover(status, kind):
    failing = claude_error(status, kind)
    replies = iter([failing, failing, lambda r: httpx2.Response(200, json={
        "id": "m", "type": "message", "role": "assistant", "model": "claude-opus-5-5",
        "content": [{"type": "text", "text": ANSWER}], "stop_reason": "end_turn",
        "stop_sequence": None, "usage": {"input_tokens": 1, "output_tokens": 1}})])
    c = Recorder(lambda r: next(replies)(r))
    g = Recorder(groq_ok)
    chain = Chain(claude(c), groq(g))
    assert chain.ask().text == "ok"
    assert (c.calls, g.calls) == (3, 0)
    assert len(chain.sleeps) == 2 and all(0 <= s <= 8 for s in chain.sleeps)


def test_bad_request_and_auth_are_not_retried():
    c = Recorder(claude_error(400, "invalid_request_error"))
    g = Recorder(lambda r: httpx2.Response(401, json={"error": {"message": "bad key"}}))
    o = Recorder(ollama_ok)
    chain = Chain(claude(c), groq(g), ollama(o))
    assert chain.ask().text == "ok"
    assert (c.calls, g.calls, o.calls) == (1, 1, 1)
    assert chain.sleeps == []


def test_invalid_output_moves_to_next_model_without_retry():
    g = Recorder(lambda r: httpx2.Response(200, json={
        "choices": [{"message": {"content": '{"wrong": 1}'}, "finish_reason": "stop"}]}))
    o = Recorder(ollama_ok)
    chain = Chain(groq(g), ollama(o))
    assert chain.ask().text == "ok"
    assert (g.calls, o.calls) == (1, 1)


def test_network_errors_and_timeouts_are_retried():
    def refused(request):
        raise httpx2.ConnectError("connection refused")

    o = Recorder(refused)
    chain = Chain(ollama(o), attempts=2)
    with pytest.raises(LlmUnavailable, match="ConnectError"):
        chain.ask()
    assert o.calls == 2

    class Slow:
        name = "slow"
        calls = 0

        async def structured(self, **kw):
            Slow.calls += 1
            await asyncio.sleep(1)

    g = Recorder(groq_ok)
    chain = Chain(Slow(), groq(g), attempts=2, timeout_s=0.01)
    assert chain.ask().text == "ok"
    assert (Slow.calls, g.calls) == (2, 1)


def test_all_unreachable_is_unavailable_else_error():
    down = Recorder(claude_error(503, "api_error"))
    chain = Chain(claude(down), groq(Recorder(lambda r: httpx2.Response(503))), attempts=1)
    with pytest.raises(LlmUnavailable, match="Claude 503.*Groq 503"):
        chain.ask()

    chain = Chain(claude(Recorder(claude_error(401, "authentication_error"))),
                  groq(Recorder(lambda r: httpx2.Response(400, json={"error": "bad"}))))
    with pytest.raises(LlmError, match="Groq 400"):
        chain.ask()


def test_deadline_stops_retries():
    c = Recorder(claude_error(429, "rate_limit_error", {"retry-after": "30"}))
    g = Recorder(groq_ok)
    chain = Chain(claude(c), groq(g), deadline_s=10)
    assert chain.ask().text == "ok"
    assert (c.calls, g.calls) == (1, 1), "a 30 s wait does not fit in 10 s: next model"
    assert chain.sleeps == []


def test_groq_and_ollama_requests():
    seen = {}

    def capture(name, reply):
        def handler(request):
            seen[name] = (str(request.url), request.headers.get("authorization"),
                          json.loads(request.content))
            return reply(request)
        return handler

    llm = groq(capture("groq", groq_ok))
    asyncio.run(llm.structured(system="sys", prompt="p", output=WhatIfSummary, effort="xhigh"))
    url, auth, body = seen["groq"]
    assert url == "https://api.groq.com/openai/v1/chat/completions"
    assert auth == "Bearer gsk-test"
    assert body["response_format"]["type"] == "json_schema"
    assert body["response_format"]["json_schema"]["schema"]["title"] == "WhatIfSummary"
    assert body["reasoning_effort"] == "high"
    assert body["messages"][0]["content"].startswith("sys")
    assert body["messages"][1] == {"role": "user", "content": "p"}

    llm = groq(capture("groq2", groq_ok), model="llama-3.3-70b-versatile")
    asyncio.run(llm.structured(system="s", prompt="p", output=WhatIfSummary, effort="low"))
    assert "reasoning_effort" not in seen["groq2"][2]

    llm = ollama(capture("ollama", ollama_ok))
    asyncio.run(llm.structured(system="s", prompt="p", output=WhatIfSummary, effort="low"))
    url, auth, body = seen["ollama"]
    assert url == "http://127.0.0.1:11434/api/chat"
    assert auth is None
    assert (body["model"], body["stream"]) == ("qwen3.5:4b", False)
    assert body["format"]["title"] == "WhatIfSummary"


def test_truncated_answers_are_errors():
    g = groq(lambda r: httpx2.Response(200, json={
        "choices": [{"message": {"content": '{"te'}, "finish_reason": "length"}]}))
    with pytest.raises(LlmError, match="tronquée"):
        asyncio.run(g.structured(system="s", prompt="p", output=WhatIfSummary, effort="low"))


def test_models_from_env():
    names = lambda env: [m.name for m, _ in models_from_env(env)]
    assert names({}) == ["claude:claude-opus-5-5"]
    env = {"GROQ_API_KEY": "gsk", "EDT_AI_OLLAMA_MODEL": "qwen3:8b"}
    assert names(env) == ["claude:claude-opus-5-5", "groq:openai/gpt-oss-120b",
                          "ollama:qwen3:8b"]
    assert names(env | {"EDT_AI_PROVIDERS": "ollama,groq"}) == [
        "ollama:qwen3:8b", "groq:openai/gpt-oss-120b"]
    with pytest.raises(ValueError):
        models_from_env({"EDT_AI_PROVIDERS": "groq"})  # no key: nothing usable
    with pytest.raises(ValueError):
        models_from_env({"EDT_AI_PROVIDERS": "openai"})
