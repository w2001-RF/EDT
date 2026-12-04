"""AI assistant service (FastAPI): the LLM tier of the timetable engine.

The Rust API sends it facts (names resolved, no personal detail such as the
reason of an absence) and receives typed answers it checks again. Models in
`contract.py` are generated from the Rust OpenAPI document: do not edit.
"""
