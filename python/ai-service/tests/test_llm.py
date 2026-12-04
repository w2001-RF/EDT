"""ClaudeLlm against a mocked HTTP transport: the exact request sent to the
Messages API, and how answers and failures are handled."""

import asyncio
import json

import anthropic
import httpx2
import pytest

from ai_service.contract import ConstraintDraft, WhatIfSummary
from ai_service.llm import CachedLlm, ClaudeLlm, LlmError, LlmUnavailable


def claude(handler) -> ClaudeLlm:
    client = anthropic.AsyncAnthropic(
        api_key="test-key",
        max_retries=0,
        http_client=anthropic.DefaultAsyncHttpxClient(transport=httpx2.MockTransport(handler)),
    )
    return ClaudeLlm(client=client, model="claude-opus-5-5")


def message(text: str, stop_reason: str = "end_turn", **extra) -> dict:
    return {
        "id": "msg_test",
        "type": "message",
        "role": "assistant",
        "model": "claude-opus-5-5",
        "content": [{"type": "text", "text": text}],
        "stop_reason": stop_reason,
        "stop_sequence": None,
        "usage": {"input_tokens": 120, "output_tokens": 40},
        **extra,
    }


def test_request_shape_and_parsed_answer():
    seen = {}

    def handler(request: httpx2.Request) -> httpx2.Response:
        seen["url"] = str(request.url)
        seen["beta"] = request.headers.get("anthropic-beta", "")
        seen["body"] = json.loads(request.content)
        answer = {
            "constraint": {"type": "SubjectInMorning", "subject": 1,
                           "strength": {"kind": "soft", "weight": 5}},
            "explanation": "Les maths le matin.",
        }
        return httpx2.Response(200, json=message(json.dumps(answer)))

    draft = asyncio.run(
        claude(handler).structured(
            system="sys", prompt="Les maths plutôt le matin", output=ConstraintDraft, effort="low"
        )
    )
    assert draft.constraint.root.subject.root == 1

    body = seen["body"]
    assert seen["url"].startswith("https://api.anthropic.com/v1/messages")
    assert "server-side-fallback-2026-07-01" in seen["beta"]
    assert body["model"] == "claude-opus-5-5"
    assert body["fallbacks"] == "default"
    assert body["thinking"] == {"type": "adaptive"}
    assert body["output_config"]["effort"] == "low"
    fmt = body["output_config"]["format"]
    assert fmt["type"] == "json_schema"
    assert "oneOf" not in json.dumps(fmt["schema"]), "structured outputs need anyOf"
    assert body["messages"] == [{"role": "user", "content": "Les maths plutôt le matin"}]
    assert body["system"] == "sys"


def test_refusal_and_truncation_are_errors():
    refusal = message("", "refusal", stop_details={"type": "refusal", "category": None,
                                                   "explanation": None})
    llm = claude(lambda r: httpx2.Response(200, json=refusal))
    with pytest.raises(LlmError, match="refusé"):
        asyncio.run(llm.structured(system="s", prompt="p", output=WhatIfSummary, effort="low"))

    llm = claude(lambda r: httpx2.Response(200, json=message('{"te', "max_tokens")))
    with pytest.raises(LlmError, match="tronquée"):
        asyncio.run(llm.structured(system="s", prompt="p", output=WhatIfSummary, effort="low"))


def test_bad_credentials_mean_unavailable():
    error = {"type": "error", "error": {"type": "authentication_error", "message": "invalid x-api-key"}}
    llm = claude(lambda r: httpx2.Response(401, json=error))
    with pytest.raises(LlmUnavailable):
        asyncio.run(llm.structured(system="s", prompt="p", output=WhatIfSummary, effort="low"))


def test_missing_credentials_mean_unavailable(monkeypatch):
    for name in ("ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"):
        monkeypatch.delenv(name, raising=False)
    client = anthropic.AsyncAnthropic(
        max_retries=0,
        http_client=anthropic.DefaultAsyncHttpxClient(
            transport=httpx2.MockTransport(lambda r: httpx2.Response(500))
        ),
    )
    llm = ClaudeLlm(client=client, model="claude-opus-5-5")
    with pytest.raises(LlmUnavailable, match="ant auth login"):
        asyncio.run(llm.structured(system="s", prompt="p", output=WhatIfSummary, effort="low"))


def test_identical_questions_hit_the_cache(fake):
    fake.answers["WhatIfSummary"] = {"text": "ok"}
    cached = CachedLlm(fake, max_entries=2)

    def ask(prompt):
        return asyncio.run(
            cached.structured(system="s", prompt=prompt, output=WhatIfSummary, effort="low")
        )

    assert ask("a").text == "ok"
    assert ask("a").text == "ok"
    assert (len(fake.calls), cached.hits) == (1, 1)
    ask("b")
    ask("c")  # evicts "a"
    ask("a")
    assert len(fake.calls) == 4
