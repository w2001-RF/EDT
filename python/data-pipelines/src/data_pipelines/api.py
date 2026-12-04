"""The few calls to the Rust API the pipelines need."""

from __future__ import annotations

from typing import Any

import httpx

from .contract import ImportReport, SchoolData


class ApiError(Exception):
    pass


class Api:
    def __init__(self, base_url: str, client: httpx.Client | None = None):
        self.http = client or httpx.Client(base_url=base_url.rstrip("/"), timeout=60)

    def _check(self, r: httpx.Response) -> Any:
        if r.is_error:
            try:
                message = r.json().get("error", r.text)
            except ValueError:
                message = r.text
            raise ApiError(f"{r.request.method} {r.request.url.path} : {r.status_code} {message}")
        return r.json()

    def get(self, path: str) -> Any:
        return self._check(self.http.get(path))

    def school_data(self) -> SchoolData:
        """The school as it is now (to export a filled workbook)."""
        instance = self.get("/api/instance")
        constraints = self.get("/api/constraints")
        return SchoolData.model_validate(
            {
                **{k: instance[k] for k in ("teachers", "rooms", "classes", "subjects", "lessons")},
                "constraints": [
                    {k: c[k] for k in ("spec", "source_text", "from_ai")} for c in constraints
                ],
            }
        )

    def import_school(self, data: SchoolData, replace: bool) -> ImportReport:
        r = self.http.post(
            "/api/instance/import",
            params={"replace": str(replace).lower()},
            json=data.model_dump(mode="json", by_alias=True),
        )
        return ImportReport.model_validate(self._check(r))
