#!/usr/bin/env python3
"""Emit the registered 72-bundle index without choosing a random schedule."""

from __future__ import annotations

import itertools
import json
from pathlib import Path


OUT = Path(__file__).resolve().parent / "bundle-index-v0.1.json"
MODELS = ["M-LUNA", "M-SOL"]
REPRESENTATIONS = ["R-AXIOM", "R-JSON", "R-SQL"]
TASKS = ["AX-B01", "AX-B02", "AX-B03", "AX-B04"]
REPLICATES = ["R01", "R02", "R03"]


def main() -> None:
    bundles = []
    for index, (model, representation, task, replicate) in enumerate(
        itertools.product(MODELS, REPRESENTATIONS, TASKS, REPLICATES), start=1
    ):
        bundles.append(
            {
                "ordinal": index,
                "bundle_id": f"{model}__{representation}__{task}__{replicate}",
                "model_condition": model,
                "representation": representation,
                "benchmark_id": task,
                "replicate": replicate,
            }
        )
    OUT.write_text(
        json.dumps(
            {
                "format": "axiom-agent-bundle-index",
                "version": "0.1",
                "status": "canonical-index-only",
                "registered_seed": "radishaxiom-agent-representation-v0.1",
                "permutation": "pending-execution-lock",
                "bundle_count": len(bundles),
                "bundles": bundles,
            },
            ensure_ascii=False,
            indent=2,
        )
        + "\n"
    )


if __name__ == "__main__":
    main()
