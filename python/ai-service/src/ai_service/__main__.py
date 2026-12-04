"""`python -m ai_service`: serves on EDT_AI_BIND (default 127.0.0.1:8090)."""

import logging
import os

import uvicorn

from .app import app_from_env


def main() -> None:
    logging.basicConfig(level=os.environ.get("EDT_AI_LOG", "INFO"))
    host, _, port = os.environ.get("EDT_AI_BIND", "127.0.0.1:8090").rpartition(":")
    uvicorn.run(app_from_env(), host=host or "127.0.0.1", port=int(port))


if __name__ == "__main__":
    main()
