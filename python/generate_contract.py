"""Generates the Pydantic models of both Python services from the Rust
OpenAPI document (`packages/api-client/openapi.json`): one contract, defined
once in Rust.

    uv run --project python/ai-service python python/generate_contract.py

`pnpm --filter @edt/api-client generate` runs it after the TypeScript
types; CI fails when the committed files differ from the generated ones.
"""

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SPEC = ROOT / "packages" / "api-client" / "openapi.json"
TARGETS = [
    ROOT / "python" / "ai-service" / "src" / "ai_service" / "contract.py",
    ROOT / "python" / "data-pipelines" / "src" / "data_pipelines" / "contract.py",
]
OPTIONS = [
    "--input-file-type", "openapi",
    "--output-model-type", "pydantic_v2.BaseModel",
    "--target-python-version", "3.12",
    "--use-annotated",
    "--field-constraints",
    "--use-union-operator",
    "--enum-field-as-literal", "all",
    "--use-standard-collections",
    "--use-title-as-name",
    "--disable-timestamp",
    "--formatters", "builtin",
    "--custom-file-header",
    "# Generated from packages/api-client/openapi.json by python/generate_contract.py.\n"
    "# Do not edit: change the Rust types, then regenerate.",
]


def main() -> int:
    for target in TARGETS:
        cmd = [sys.executable, "-m", "datamodel_code_generator", "--input", str(SPEC),
               "--output", str(target), *OPTIONS]
        result = subprocess.run(cmd, capture_output=True, text=True)
        if result.returncode != 0:
            sys.stderr.write(result.stderr)
            return result.returncode
        print(f"wrote {target.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
