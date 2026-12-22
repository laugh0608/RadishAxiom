#!/usr/bin/env python3
"""Exercise every offline request combination and reject context leakage."""

from __future__ import annotations

import itertools
import json
import sys
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path


HERE = Path(__file__).resolve().parent
spec = spec_from_file_location("assembler", HERE / "assemble-public-request.py")
assert spec and spec.loader
assembler = module_from_spec(spec)
spec.loader.exec_module(assembler)

FORBIDDEN_CONTEXT = (
    "candidates/",
    "expected/",
    "boundary.input.json",
    "invalid.input.json",
    "execution-lock.json",
    "registration.sha256",
    ".git/",
)


def main() -> None:
    count = 0
    for model, representation, task, regime in itertools.product(
        sorted(assembler.MODELS),
        sorted(assembler.REPRESENTATION_CARDS),
        sorted(assembler.TASKS),
        sorted(assembler.PROMPT_REGIMES),
    ):
        request = assembler.assemble(model, representation, task, regime)
        assert request["audit"]["formal_model_call"] is False
        assert request["audit"]["model_revision"] is None
        context_text = json.dumps(request["model_context"], ensure_ascii=False)
        for forbidden in FORBIDDEN_CONTEXT:
            assert forbidden not in context_text, (model, representation, task, regime, forbidden)
        assert request["model_context"]["task_card"]["benchmark_id"] == task
        assert (request["model_context"]["worked_examples"] is None) == (regime == "P0")
        assert len(request["audit"]["materials"]) == (3 if regime == "P0" else 4)
        count += 1
    assert count == 48
    print(f"offline request assembly passed: {count} combinations")


if __name__ == "__main__":
    try:
        main()
    except AssertionError as error:
        print(f"offline request assembly failed: {error}", file=sys.stderr)
        raise
