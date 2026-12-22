#!/usr/bin/env python3
"""Create a digest manifest for offline execution materials."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
OUT = HERE / "materials-manifest.json"


def digest(path: Path) -> str:
    return "sha256:" + hashlib.sha256(path.read_bytes()).hexdigest()


def file_entry(path: Path) -> dict[str, str]:
    return {"path": path.relative_to(ROOT).as_posix(), "sha256": digest(path)}


def main() -> None:
    files = [
        path
        for path in sorted(HERE.rglob("*"))
        if path.is_file() and path.name != OUT.name
    ]
    manifest = {
        "format": "axiom-agent-execution-materials-manifest",
        "version": "0.1",
        "status": "prepared-partial",
        "formal_model_calls_authorized": False,
        "prepared_materials": {
            "common_system_prompt": "common-system-prompt-v0.1.txt",
            "representation_cards": [
                "representation-cards/sql-select-v0.1.md",
                "representation-cards/neutral-plan-json-v0.1.md",
                "representation-cards/axiom-projection-v0.1.md",
            ],
            "few_shot_demonstrations": "few-shot-demonstrations-v0.1.md",
            "public_task_cards": [
                "task-cards/ax-b01.json",
                "task-cards/ax-b02.json",
                "task-cards/ax-b03.json",
                "task-cards/ax-b04.json",
            ],
            "request_assembly_rules": "request-assembly-rules-v0.1.json",
            "offline_request_assembler": "assemble-public-request.py",
            "offline_assembly_check": "check-offline-assembly.py",
            "bundle_index": "bundle-index-v0.1.json",
            "component_matrix": "component-matrix.md",
        },
        "reusable_existing_components": {
            "obligation_generator": {
                "path": "crates/axiom-ir/src/obligations.rs",
                "entrypoint": "generate_obligations",
                "state": "source-reusable-after-adapter-lock",
            },
            "verification_backend": {
                "path": "crates/axiom-ir/src/verification.rs",
                "entrypoint": "preview_verification",
                "state": "source-reusable-after-host-lock",
            },
            "evidence_review": {
                "path": "crates/axiom-ir/src/evidence_review.rs",
                "state": "source-reusable-after-evidence-profile-lock",
            },
            "independent_checker": {
                "path": "../RadishAxiomChecker",
                "state": "cross-repository-digest-and-entrypoint-still-pending",
            },
        },
        "pending_execution_lock_materials": [
            "exact-model-revisions",
            "representation-adapters",
            "host-executor",
            "evidence-generator",
            "independent-evidence-checker",
            "scorer",
            "deterministic-schedule-permutation",
        ],
        "files": [file_entry(path) for path in files],
    }
    OUT.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main()
