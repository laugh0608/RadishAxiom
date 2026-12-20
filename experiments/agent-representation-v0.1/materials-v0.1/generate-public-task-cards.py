#!/usr/bin/env python3
"""Build public Agent task cards without copying hidden benchmark materials."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[3]
OUT = Path(__file__).resolve().parent / "task-cards"
SUMMARIES = {
    "AX-B01": "Keep settled orders, compute net_cents as subtotal_cents minus discount_cents including zero, and omit pending orders.",
    "AX-B02": "For each order, look up exactly one customer by customer_id and emit the order_id with that customer's tier.",
    "AX-B03": "Group usage_events by account_id and emit one row per account with event_count and the sum of units.",
    "AX-B04": "Retain every ticket and project only the public ticket_id, category, and priority fields.",
}


def digest(path: Path) -> str:
    return "sha256:" + hashlib.sha256(path.read_bytes()).hexdigest()


def load(path: Path):
    return json.loads(path.read_text())


def make_card(task_path: Path) -> dict:
    task = load(task_path)
    benchmark_id = task["benchmark_id"]
    task_dir = task_path.parent
    base_input = task_dir / "fixtures/base.input.json"
    base_golden = task_dir / "fixtures/base.golden.json"
    return {
        "format": "axiom-agent-public-task-card",
        "version": "0.1",
        "benchmark_id": benchmark_id,
        "corpus_version": task["corpus_version"],
        "semantic_summary": SUMMARIES[benchmark_id],
        "input_ports": task["input_ports"],
        "output": task["output"],
        "task_contract_ids": task["task_contract_ids"],
        "public_base": {
            "input": load(base_input),
            "input_sha256": digest(base_input),
            "golden_output": load(base_golden),
            "golden_output_sha256": digest(base_golden),
        },
        "output_rules": {
            "one_candidate": True,
            "complete_candidate": True,
            "no_markdown_fence": True,
            "no_extra_prose": True,
        },
        "excluded_materials": [
            "boundary_input",
            "boundary_golden_output",
            "invalid_input",
            "all_candidates",
            "expected_evidence",
            "hidden_results",
            "other_trial_answers",
        ],
    }


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for task_path in sorted((ROOT / "benchmarks/keyed-finite-table-v0.1").glob("ax-b*/task.json")):
        card = make_card(task_path)
        out = OUT / f"{card['benchmark_id'].lower()}.json"
        out.write_text(json.dumps(card, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main()
