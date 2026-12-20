#!/usr/bin/env python3
"""Assemble an auditable offline request without contacting a model service."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path


HERE = Path(__file__).resolve().parent
CARD_DIR = HERE / "representation-cards"
TASK_DIR = HERE / "task-cards"
COMMON_PROMPT = HERE / "common-system-prompt-v0.1.txt"
DEMOS = HERE / "few-shot-demonstrations-v0.1.md"

REPRESENTATION_CARDS = {
    "R-SQL": CARD_DIR / "sql-select-v0.1.md",
    "R-JSON": CARD_DIR / "neutral-plan-json-v0.1.md",
    "R-AXIOM": CARD_DIR / "axiom-projection-v0.1.md",
}
MODELS = {"M-LUNA", "M-SOL"}
TASKS = {"AX-B01", "AX-B02", "AX-B03", "AX-B04"}
PROMPT_REGIMES = {"P0", "P1"}


def sha256(path: Path) -> str:
    return "sha256:" + hashlib.sha256(path.read_bytes()).hexdigest()


def read(path: Path) -> str:
    return path.read_text()


def load_task(task: str) -> dict:
    path = TASK_DIR / f"{task.lower()}.json"
    card = json.loads(path.read_text())
    expected = {
        "format", "version", "benchmark_id", "corpus_version", "semantic_summary",
        "input_ports", "output", "task_contract_ids", "public_base", "output_rules",
        "excluded_materials",
    }
    if set(card) != expected:
        raise ValueError(f"unexpected task-card keys: {sorted(set(card) ^ expected)}")
    if card["benchmark_id"] != task:
        raise ValueError(f"task-card benchmark mismatch: {task}")
    public_base = card["public_base"]
    if set(public_base) != {"input", "input_sha256", "golden_output", "golden_output_sha256"}:
        raise ValueError("task-card public_base contains unexpected material")
    return card


def task_context(card: dict) -> dict:
    base = card["public_base"]
    return {
        "format": card["format"],
        "version": card["version"],
        "benchmark_id": card["benchmark_id"],
        "corpus_version": card["corpus_version"],
        "semantic_summary": card["semantic_summary"],
        "input_ports": card["input_ports"],
        "output": card["output"],
        "task_contract_ids": card["task_contract_ids"],
        "public_base": {
            "input": base["input"],
            "golden_output": base["golden_output"],
        },
        "output_rules": card["output_rules"],
    }


def assemble(model: str, representation: str, task: str, prompt_regime: str) -> dict:
    if model not in MODELS:
        raise ValueError(f"unknown model condition: {model}")
    if representation not in REPRESENTATION_CARDS:
        raise ValueError(f"unknown representation: {representation}")
    if task not in TASKS:
        raise ValueError(f"unknown task: {task}")
    if prompt_regime not in PROMPT_REGIMES:
        raise ValueError(f"unknown prompt regime: {prompt_regime}")

    task_path = TASK_DIR / f"{task.lower()}.json"
    card_path = REPRESENTATION_CARDS[representation]
    audit_materials = [
        ("common-system-prompt", COMMON_PROMPT),
        ("representation-card", card_path),
        ("public-task-card", task_path),
    ]
    if prompt_regime == "P1":
        audit_materials.append(("few-shot-demonstrations", DEMOS))
    audit = {
        "bundle": {
            "model_condition": model,
            "representation": representation,
            "benchmark_id": task,
            "prompt_regime": prompt_regime,
        },
        "model_revision": None,
        "formal_model_call": False,
        "materials": [
            {"role": role, "path": path.relative_to(HERE).as_posix(), "sha256": sha256(path)}
            for role, path in audit_materials
        ],
    }
    context = {
        "system_prompt": read(COMMON_PROMPT),
        "representation_card": read(card_path),
        "prompt_regime": prompt_regime,
        "worked_examples": read(DEMOS) if prompt_regime == "P1" else None,
        "task_card": task_context(load_task(task)),
    }
    return {
        "format": "axiom-agent-offline-request",
        "version": "0.1",
        "audit": audit,
        "model_context": context,
    }


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--model", required=True, choices=sorted(MODELS))
    parser.add_argument("--representation", required=True, choices=sorted(REPRESENTATION_CARDS))
    parser.add_argument("--task", required=True, choices=sorted(TASKS))
    parser.add_argument("--prompt-regime", required=True, choices=sorted(PROMPT_REGIMES))
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    result = assemble(args.model, args.representation, args.task, args.prompt_regime)
    encoded = json.dumps(result, ensure_ascii=False, indent=2) + "\n"
    if args.output:
        args.output.write_text(encoded)
    else:
        print(encoded, end="")


if __name__ == "__main__":
    main()
