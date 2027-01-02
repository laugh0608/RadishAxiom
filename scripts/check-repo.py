#!/usr/bin/env python3
"""Dependency-free repository governance and text hygiene checks."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

from architecture_map import check_architecture_map
from contract_layout import check_contract_layout
from markdown_links import check_markdown_links

REPO_ROOT = Path(__file__).resolve().parents[1]
MAX_PATH_LENGTH = 180
MAX_FILE_BYTES = 10 * 1024 * 1024
CLAUDE_POINTER = "# Claude Code Entry\n\nSee @AGENTS.md\n"
MAX_AGENTS_LINES = 300
MAX_AGENTS_BYTES = 20480
MAX_CURRENT_STATUS_BYTES = 10000

REQUIRED_FILES = (
    "docs/adr/0026-p4-concrete-target-replay.md",
    "docs/query/p4-concrete-target-replay-v0.1.md",
    "crates/axiom-ir/src/replay.rs",
    "scripts/generate-p4b-replay-vectors.py",
    "scripts/generate-p4b-hand-vectors.py",
    "scripts/p4b_replay_semantics.py",
    "scripts/check-p4b-replay.py",
    "docs/adr/0025-p4-request-response-model-decoding.md",
    "docs/query/p4-request-response-model-v0.1.md",
    "contracts/solver-model/v0.1/README.md",
    "contracts/solver-model/v0.1/inputs/composite.jcs",
    "contracts/solver-model/v0.1/inputs/deep-type.jcs",
    "contracts/solver-model/v0.1/hand-cases.json",
    "scripts/generate-p4a-model-vectors.py",
    "scripts/check-p4a-model-world.py",
    "crates/axiom-ir/src/solver.rs",
    ".editorconfig",
    ".gitattributes",
    ".radish-layout/check.sh",
    ".radish-layout/policy.tsv",
    "scripts/contract_layout.py",
    "scripts/test-contract-layout.py",
    "scripts/rax",
    ".gitignore",
    ".github/PULL_REQUEST_TEMPLATE.md",
    ".github/ISSUE_TEMPLATE/bug-report.yml",
    ".github/ISSUE_TEMPLATE/config.yml",
    ".github/ISSUE_TEMPLATE/semantic-proposal.yml",
    ".github/rulesets/README.md",
    ".github/rulesets/master-protection.json",
    ".github/workflows/pr-check.yml",
    ".github/actions/setup-rust/action.yml",
    "AGENTS.md",
    "CLAUDE.md",
    "CODE_OF_CONDUCT.md",
    "CONTRIBUTING.md",
    "Cargo.lock",
    "Cargo.toml",
    "LICENSE",
    "THIRD_PARTY_NOTICES.md",
    "README.md",
    "SECURITY.md",
    "crates/checker-runtime/Cargo.toml",
    "crates/checker-runtime/src/archive.rs",
    "crates/checker-runtime/src/attempt.rs",
    "crates/checker-runtime/src/canonical.rs",
    "crates/checker-runtime/src/lib.rs",
    "crates/checker-runtime/src/policy.rs",
    "crates/checker-runtime/src/portable_path.rs",
    "crates/checker-runtime/src/qualification.rs",
    "crates/checker-runtime/src/receipt.rs",
    "crates/checker-runtime/src/registration.rs",
    "crates/checker-runtime/src/selection.rs",
    "crates/checker-runtime/src/sha256.rs",
    "crates/digest/Cargo.toml",
    "crates/digest/src/lib.rs",
    "scripts/generate-ir-type-vectors.py",
    "scripts/generate-ir-node-vectors.py",
    "scripts/generate-ir-contract-vectors.py",
    "scripts/generate-ir-document-vectors.py",
    "scripts/generate-ir-v02-vectors.py",
    "docs/adr/0017-ir-v0.2-support-boundaries-and-migration.md",
    "docs/ir/axiom-ir-v0.2.md",
    "docs/ir/ir-v0.1-to-v0.2-migration.md",
    "docs/semantics/keyed-finite-table-semantics-v0.2.md",
    "crates/axiom-ir/tests/fixtures/v0.2/README.md",
    "scripts/generate-p2-profile-review.py",
    "scripts/generate-p3-query-review.py",
    "docs/query/p3-query-encoding-review.md",
    "docs/query/p3-query-review/README.md",
    "docs/query/p3-query-review/materials.json",
    "docs/adr/0019-map-filter-query-encoding.md",
    "docs/query/map-filter-query-v0.1.md",
    "contracts/map-filter-query/v0.1/README.md",
    "contracts/map-filter-query/v0.1/cases.json",
    "scripts/generate-p3-query-vectors.py",
    "scripts/p3_query_semantics.py",
    "scripts/check-p3-query-semantics.py",
    "crates/axiom-ir/src/query.rs",
    "crates/axiom-ir/tests/query.rs",
    "docs/adr/0020-map-filter-node-totality.md",
    "docs/query/map-filter-query-v0.2.md",
    "docs/query/p3-node-totality-review.md",
    "contracts/map-filter-query/v0.2/README.md",
    "contracts/map-filter-query/v0.2/cases.json",
    "contracts/map-filter-query/v0.2/v0.1-baseline.tsv",
    "scripts/generate-p3-totality-vectors.py",
    "scripts/p3_totality_semantics.py",
    "scripts/check-p3-totality-semantics.py",
    "crates/axiom-ir/src/query/tests/totality.rs",
    "docs/adr/0021-map-filter-key-cardinality.md",
    "docs/query/map-filter-query-v0.3.md",
    "docs/query/p3-key-cardinality-review.md",
    "contracts/map-filter-query/v0.3/README.md",
    "contracts/map-filter-query/v0.3/cases.json",
    "contracts/map-filter-query/v0.3/v0.2-baseline.tsv",
    "scripts/generate-p3-cardinality-vectors.py",
    "scripts/p3_cardinality_semantics.py",
    "scripts/check-p3-cardinality-semantics.py",
    "crates/axiom-ir/src/query/tests/cardinality.rs",
    "crates/axiom-ir/src/query/coverage.rs",
    "crates/axiom-ir/src/query/tests/row_coverage.rs",
    "docs/adr/0022-map-filter-row-coverage.md",
    "docs/query/map-filter-query-v0.4.md",
    "docs/query/p3-row-coverage-review.md",
    "contracts/map-filter-query/v0.4/README.md",
    "contracts/map-filter-query/v0.4/cases.json",
    "contracts/map-filter-query/v0.4/v0.3-baseline.tsv",
    "scripts/generate-p3-coverage-vectors.py",
    "scripts/p3_coverage_semantics.py",
    "scripts/check-p3-coverage-semantics.py",
    "crates/axiom-ir/src/origins.rs",
    "crates/axiom-ir/src/origins/build.rs",
    "crates/axiom-ir/src/origins/encoding.rs",
    "crates/axiom-ir/src/origins/expressions.rs",
    "crates/axiom-ir/src/origins/nodes.rs",
    "crates/axiom-ir/src/origins/tests.rs",
    "docs/adr/0024-core-field-origin-derivation.md",
    "docs/query/core-field-origin-v0.1.md",
    "docs/query/field-origin-and-p4-interface-review.md",
    "contracts/core-field-origin/v0.1/README.md",
    "contracts/core-field-origin/v0.1/cases.tsv",
    "contracts/core-field-origin/v0.1/hand-checks.json",
    "contracts/core-field-origin/v0.1/sources.json",
    "scripts/p3_origin_derivation.py",
    "scripts/p3_origin_cases.py",
    "scripts/generate-p3-origin-vectors.py",
    "scripts/check-p3-origin-derivations.py",
    "crates/axiom-ir/src/effects.rs",
    "crates/axiom-ir/src/effects/rules.rs",
    "crates/axiom-ir/src/effects/encoding.rs",
    "crates/axiom-ir/src/effects/tests.rs",
    "docs/adr/0023-core-empty-effect-derivation.md",
    "docs/query/core-empty-effects-v0.1.md",
    "docs/query/p3-structural-obligations-and-p4-review.md",
    "contracts/core-empty-effects/v0.1/README.md",
    "contracts/core-empty-effects/v0.1/cases.tsv",
    "contracts/core-empty-effects/v0.1/sources.json",
    "scripts/p3_effect_derivation.py",
    "scripts/generate-p3-effect-vectors.py",
    "scripts/check-p3-effect-derivations.py",
    "docs/evidence/p2-obligation-profile-review.md",
    "docs/evidence/p2-profile-review/README.md",
    "docs/adr/0018-ir-derived-obligation-profile.md",
    "docs/evidence/ir-derived-obligations-v0.2.md",
    "contracts/ir-derived-obligations/v0.2/README.md",
    "crates/axiom-ir/src/obligations.rs",
    "crates/axiom-ir/tests/obligations.rs",
    "crates/checker-runtime/src/store.rs",
    "crates/checker-runtime/src/store/evidence.rs",
    "benchmarks/keyed-finite-table-v0.1/README.md",
    "benchmarks/keyed-finite-table-v0.1/corpus.json",
    "contracts/README.md",
    "contracts/checker-runtime-payloads/v0.1/README.md",
    "contracts/checker-runtime-payloads/v0.1/contract.json",
    "contracts/checker-runtime-payloads/v0.1/fixtures/launcher-negative/expected.json",
    "contracts/checker-runtime-payloads/v0.1/fixtures/negative/expected.json",
    "contracts/checker-runtime-payloads/v0.1/launcher-policy.jcs",
    "contracts/checker-runtime-payloads/v0.1/records/checker-go0.1-dev-darwin-arm64-current-registered-inactive.json",
    "contracts/checker-runtime-payloads/v0.1/records/checker-go0.1-dev-darwin-arm64-historical.json",
    "contracts/checker-runtime-payloads/v0.1/schemas/checker-runtime-launcher-policy.schema.json",
    "contracts/checker-runtime-payloads/v0.1/schemas/checker-runtime-payload-registration.schema.json",
    "contracts/execution-profiles/v0.1/README.md",
    "contracts/execution-profiles/v0.1/contract.json",
    "contracts/execution-profiles/v0.1/fixtures/negative/expected.json",
    "contracts/execution-profiles/v0.1/manifest.jcs",
    "contracts/execution-profiles/v0.1/schemas/execution-profile-set.schema.json",
    "contracts/independent-check/v0.1/README.md",
    "contracts/independent-check/v0.1/contract.json",
    "contracts/implementation-readiness/v0.1/README.md",
    "contracts/implementation-readiness/v0.1/contract.json",
    "contracts/implementation-readiness/v0.1/fixtures/negative/expected.json",
    "contracts/implementation-readiness/v0.1/manifest.jcs",
    "contracts/implementation-readiness/v0.1/schemas/implementation-readiness-manifest.schema.json",
    "contracts/keyed-finite-table-checker-bundles/v0.1/README.md",
    "contracts/keyed-finite-table-checker-bundles/v0.1/bundle-set.jcs",
    "contracts/keyed-finite-table-checker-bundles/v0.1/contract.json",
    "contracts/keyed-finite-table-checker-bundles/v0.1/schemas/keyed-finite-table-checker-bundle-set.schema.json",
    "contracts/pipeline-artifacts/v0.1/README.md",
    "contracts/pipeline-artifacts/v0.1/contract.json",
    "contracts/pipeline-artifacts/v0.1/fixtures/expected.json",
    "contracts/pipeline-artifacts/v0.1/schemas/axiom-host-data.schema.json",
    "contracts/pipeline-artifacts/v0.1/schemas/axiom-obligation-set.schema.json",
    "contracts/pipeline-artifacts/v0.1/schemas/axiom-pipeline-receipt.schema.json",
    "contracts/pipeline-artifacts/v0.2/README.md",
    "contracts/pipeline-artifacts/v0.2/schemas/axiom-pipeline-receipt.schema.json",
    "contracts/toolchain-adapters/v0.1/README.md",
    "contracts/toolchain-adapters/v0.1/registry.json",
    "contracts/toolchain-adapters/v0.1/schemas/toolchain-adapter-identities.schema.json",
    "contracts/toolchain-payload-acceptance/v0.1/README.md",
    "contracts/toolchain-payload-acceptance/v0.1/contract.json",
    "contracts/toolchain-payload-acceptance/v0.1/fixtures/negative/expected.json",
    "contracts/toolchain-payload-acceptance/v0.1/observations/cargo-1.97.1-aarch64-apple-darwin.inspection.json",
    "contracts/toolchain-payload-acceptance/v0.1/observations/clippy-1.97.1-aarch64-apple-darwin.inspection.json",
    "contracts/toolchain-payload-acceptance/v0.1/observations/go1.26.7-darwin-arm64.inspection.json",
    "contracts/toolchain-payload-acceptance/v0.1/observations/go1.26.7-source.inspection.json",
    "contracts/toolchain-payload-acceptance/v0.1/observations/rust-std-1.97.1-aarch64-apple-darwin.inspection.json",
    "contracts/toolchain-payload-acceptance/v0.1/observations/rustc-1.97.1-aarch64-apple-darwin.inspection.json",
    "contracts/toolchain-payload-acceptance/v0.1/observations/rustc-1.97.1-source.inspection.json",
    "contracts/toolchain-payload-acceptance/v0.1/observations/rustfmt-1.97.1-aarch64-apple-darwin.inspection.json",
    "contracts/toolchain-payload-acceptance/v0.1/records/cargo-1.97.1-aarch64-apple-darwin.acceptance.json",
    "contracts/toolchain-payload-acceptance/v0.1/records/clippy-1.97.1-aarch64-apple-darwin.acceptance.json",
    "contracts/toolchain-payload-acceptance/v0.1/records/go1.26.7-darwin-arm64.acceptance.json",
    "contracts/toolchain-payload-acceptance/v0.1/records/go1.26.7-source.acceptance.json",
    "contracts/toolchain-payload-acceptance/v0.1/records/rust-std-1.97.1-aarch64-apple-darwin.acceptance.json",
    "contracts/toolchain-payload-acceptance/v0.1/records/rustc-1.97.1-aarch64-apple-darwin.acceptance.json",
    "contracts/toolchain-payload-acceptance/v0.1/records/rustc-1.97.1-source.acceptance.json",
    "contracts/toolchain-payload-acceptance/v0.1/records/rustfmt-1.97.1-aarch64-apple-darwin.acceptance.json",
    "contracts/toolchain-payload-acceptance/v0.1/schemas/toolchain-payload-acceptance-record.schema.json",
    "contracts/toolchain-payload-acceptance/v0.1/schemas/toolchain-tar-inspection-observation.schema.json",
    "docs/README.md",
    "docs/STANDARDS.md",
    "docs/adr/0001-branch-and-pr-governance.md",
    "docs/adr/0011-checker-runtime-launcher-installation-and-activation.md",
    "docs/adr/0012-product-checker-runtime-host-and-persistence-interface.md",
    "docs/benchmarks/keyed-finite-table-corpus-v0.md",
    "docs/checker-runtime-rust-first-slice-review.md",
    "docs/checker-runtime-darwin-filesystem-review.md",
    "docs/checker-runtime-darwin-store-slice-review.md",
    "docs/checker-runtime-evidence-store-slice-review.md",
    "docs/runtime/checker-runtime-rust-receipt-slice-review.md",
    "docs/checker-runtime-rust-store-slice-review.md",
    "docs/runtime/checker-runtime-rust-ustar-slice-review.md",
    "docs/experiments/agent-representation-preregistration-v0.md",
    "docs/governance/agent-collaboration.md",
    "docs/governance/link-errata.md",
    "docs/governance/repository-governance.md",
    "docs/licensing-strategy.md",
    "docs/product-definition.md",
    "docs/status/current.md",
    "experiments/agent-representation-v0.1/README.md",
    "experiments/agent-representation-v0.1/registration.json",
    "experiments/agent-representation-v0.1/registration.sha256",
    "scripts/check-repo.py",
    "scripts/check-repo.ps1",
    "scripts/check-repo.sh",
    "scripts/markdown_links.py",
    "scripts/test-doc-checks.py",
    "scripts/check-checker-runtime-launcher.py",
    "scripts/checker_runtime_launcher/__init__.py",
    "scripts/checker_runtime_launcher/core.py",
    "scripts/checker_runtime_launcher/qualification.py",
    "scripts/checker_runtime_launcher/tests.py",
    "scripts/checker_runtime_launcher/ustar.py",
    "scripts/generate-benchmark-corpus.py",
    "scripts/generate-checker-runtime-payloads.py",
    "scripts/generate-checker-bundle-contracts.py",
    "scripts/generate-execution-profile-contracts.py",
    "scripts/generate-independent-check-contracts.py",
    "scripts/generate-implementation-readiness.py",
    "scripts/generate-pipeline-artifact-contracts.py",
    "scripts/generate-toolchain-adapter-identities.py",
    "scripts/generate-toolchain-payload-acceptance.py",
    "scripts/inspect-toolchain-tar.py",
    "scripts/inspect-source-tar-v1.py",
    "scripts/check-source-tar-inventory.py",
    "scripts/inspect-debian-source-chain.py",
    "scripts/check-debian-source-chain.py",
    "rust-toolchain.toml",
)

TEXT_SUFFIXES = {
    ".c",
    ".cc",
    ".cfg",
    ".conf",
    ".cpp",
    ".cs",
    ".css",
    ".dart",
    ".go",
    ".h",
    ".hpp",
    ".html",
    ".ini",
    ".java",
    ".js",
    ".json",
    ".jsonc",
    ".jsx",
    ".kt",
    ".kts",
    ".md",
    ".mjs",
    ".proto",
    ".ps1",
    ".py",
    ".rax",
    ".rs",
    ".sha256",
    ".scss",
    ".sh",
    ".sql",
    ".swift",
    ".toml",
    ".ts",
    ".tsx",
    ".txt",
    ".xml",
    ".yaml",
    ".yml",
}

TEXT_NAMES = {
    "rax",
    ".dockerignore",
    ".editorconfig",
    ".gitattributes",
    ".gitignore",
    "Dockerfile",
    "LICENSE",
    "Makefile",
}

CONVENTIONAL_COMMIT = re.compile(
    r"^(feat|fix|docs|research|refactor|test|chore|ci|build|perf|revert)"
    r"(\([a-z0-9._/-]+\))?!?: .+"
)
ALLOWED_MERGE_COMMIT = re.compile(
    r"^Merge (pull request|branch|remote-tracking branch)"
)
FRONTMATTER_EXEMPT = {"AGENTS.md", "CLAUDE.md", "README.md", "CHANGELOG.md", "SKILL.md"}
VALID_FRONTMATTER_MAINTENANCE = {"frozen", "living", "normative"}
VALID_FRONTMATTER_STATUS = {"open", "partial", "done", "blocked", "closed"}
VALID_FRONTMATTER_PROJECT_LIFECYCLE = {"active", "maintenance", "paused", "frozen"}


def git(*args: str, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", *args],
        cwd=REPO_ROOT,
        check=check,
        capture_output=True,
        text=True,
    )


def repository_files() -> list[Path]:
    result = git("ls-files", "--cached", "--others", "--exclude-standard", "-z")
    return sorted(
        (REPO_ROOT / item for item in result.stdout.split("\0") if item),
        key=lambda path: path.as_posix(),
    )


def relative(path: Path) -> str:
    return path.relative_to(REPO_ROOT).as_posix()


def is_text_file(path: Path) -> bool:
    return path.name in TEXT_NAMES or path.suffix.lower() in TEXT_SUFFIXES


def check_required_files(errors: list[str]) -> None:
    for item in REQUIRED_FILES:
        if not (REPO_ROOT / item).is_file():
            errors.append(f"missing required file: {item}")


def check_paths_and_sizes(paths: list[Path], errors: list[str]) -> None:
    for path in paths:
        name = relative(path)
        if len(name) > MAX_PATH_LENGTH:
            errors.append(f"path exceeds {MAX_PATH_LENGTH} characters: {name}")
        if path.is_file() and path.stat().st_size > MAX_FILE_BYTES:
            errors.append(
                f"file exceeds 10 MiB; use an explicit artifact or LFS policy: {name}"
            )


def check_text_files(paths: list[Path], errors: list[str]) -> None:
    for path in paths:
        if not path.is_file() or not is_text_file(path):
            continue

        name = relative(path)
        data = path.read_bytes()
        if data.startswith(b"\xef\xbb\xbf"):
            errors.append(f"UTF-8 BOM is not allowed: {name}")
            continue

        try:
            text = data.decode("utf-8")
        except UnicodeDecodeError as exc:
            errors.append(f"text file is not valid UTF-8: {name}: {exc}")
            continue

        if "\x00" in text:
            errors.append(f"NUL byte found in declared text file: {name}")
        if "\r" in text:
            errors.append(f"text file must use LF line endings: {name}")
        if text and not text.endswith("\n"):
            errors.append(f"text file is missing final newline: {name}")

        for line_number, line in enumerate(text.splitlines(), start=1):
            if line.endswith((" ", "\t")):
                errors.append(f"trailing whitespace: {name}:{line_number}")


def check_json_files(paths: list[Path], errors: list[str]) -> None:
    for path in paths:
        if not path.is_file() or path.suffix.lower() != ".json":
            continue
        try:
            json.loads(path.read_text(encoding="utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            errors.append(f"invalid JSON: {relative(path)}: {exc}")


def new_doc_paths(paths: list[Path], base_ref: str | None) -> set[Path]:
    """Include local additions. In PRs also cover additions since the merge base."""
    base = "HEAD"
    if base_ref:
        merge = git("merge-base", base_ref, "HEAD", check=False)
        if merge.returncode:
            return set()  # check_diff reports an invalid ref or missing merge base.
        base = merge.stdout.strip()
        # The first PR carrying STANDARDS.md also contains pre-standard documents.
        if git("cat-file", "-e", f"{base}:docs/STANDARDS.md", check=False).returncode:
            added = git("log", "--reverse", "--format=%H", "--diff-filter=A",
                        f"{base}..HEAD", "--", "docs/STANDARDS.md")
            if added.stdout:
                base = added.stdout.splitlines()[0]
    tree = git("ls-tree", "-r", "--name-only", "-z", base, "--", "docs")
    existing = set(tree.stdout.split("\0"))
    return {
        path for path in paths
        if path.suffix.lower() == ".md" and relative(path).startswith("docs/")
        and relative(path) not in existing
        and path.name not in FRONTMATTER_EXEMPT
        and not {"third-party", "generated"}.intersection(path.relative_to(REPO_ROOT).parts)
    }


def parse_doc_frontmatter(text: str) -> dict[str, str] | None:
    if text.startswith("---\n"):
        rest = text[4:]
    elif text.startswith("---\r\n"):
        rest = text[5:]
    else:
        return None

    fields: dict[str, str] = {}
    closed = False
    for raw_line in rest.splitlines():
        if raw_line == "---":
            closed = True
            break
        stripped = raw_line.strip()
        if not stripped or stripped.startswith("#") or raw_line[0] in (" ", "\t"):
            continue
        if ":" not in raw_line:
            continue
        key, raw_value = raw_line.split(":", 1)
        key = key.strip()
        if not key:
            continue
        value = raw_value.strip()
        if len(value) >= 2 and value[0] == value[-1] and value[0] in ("'", '"'):
            value = value[1:-1].strip()
        fields[key] = value
    return fields if closed else None


def check_doc_frontmatter(new_docs: set[Path], errors: list[str]) -> None:
    docs_root = REPO_ROOT / "docs"
    if not docs_root.is_dir():
        return

    for path in sorted(set(docs_root.rglob("*.md")) | new_docs):
        if not path.is_file():
            continue
        if ".tmp" in path.relative_to(docs_root).parts:
            continue
        rel = relative(path)
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue
        fields = parse_doc_frontmatter(text)
        if path in new_docs and (fields is None or "maintenance" not in fields):
            errors.append(f"new document requires frontmatter with maintenance: {rel}")
        if fields is None:
            continue

        if "maintenance" in fields and fields["maintenance"] not in VALID_FRONTMATTER_MAINTENANCE:
            errors.append(
                f"invalid frontmatter maintenance in {rel}: {fields['maintenance']!r}"
            )

        status = fields.get("status")
        if status is not None and status not in VALID_FRONTMATTER_STATUS:
            errors.append(f"invalid frontmatter status in {rel}: {status!r}")

        needs_note = status in {"partial", "blocked"}
        if needs_note and not fields.get("statusNote"):
            errors.append(
                f"frontmatter status={status} in {rel} requires non-empty statusNote"
            )

        if "statusNote" in fields:
            if "status" not in fields:
                errors.append(f"frontmatter statusNote in {rel} requires status")
            if not fields["statusNote"] and not needs_note:
                errors.append(f"frontmatter statusNote in {rel} must be non-empty")

        if "authority" in fields and fields["authority"] != "reference":
            errors.append(
                f"invalid frontmatter authority in {rel}: {fields['authority']!r}"
            )

        lifecycle = fields.get("projectLifecycle")
        if lifecycle is not None and lifecycle not in VALID_FRONTMATTER_PROJECT_LIFECYCLE:
            errors.append(
                f"invalid frontmatter projectLifecycle in {rel}: {lifecycle!r}"
            )

        needs_lifecycle_note = lifecycle in {"paused", "frozen"}
        if needs_lifecycle_note and not fields.get("lifecycleNote"):
            errors.append(
                f"frontmatter projectLifecycle={lifecycle} in {rel} requires non-empty lifecycleNote"
            )

        if "lifecycleNote" in fields:
            if "projectLifecycle" not in fields:
                errors.append(
                    f"frontmatter lifecycleNote in {rel} requires projectLifecycle"
                )
            if not fields["lifecycleNote"] and not needs_lifecycle_note:
                errors.append(
                    f"frontmatter lifecycleNote in {rel} must be non-empty"
                )


def check_agent_files(errors: list[str]) -> None:
    agents = REPO_ROOT / "AGENTS.md"
    claude = REPO_ROOT / "CLAUDE.md"
    if claude.is_file() and claude.read_bytes() != CLAUDE_POINTER.encode("utf-8"):
        errors.append("CLAUDE.md must match the @AGENTS.md pointer template")
    if agents.is_file():
        agents_bytes = agents.read_bytes()
        agents_size = len(agents_bytes)
        if agents_size > MAX_AGENTS_BYTES:
            errors.append(
                f"AGENTS.md exceeds {MAX_AGENTS_BYTES} bytes ({agents_size} bytes)"
            )
        agents_lines = len(agents_bytes.splitlines())
        if agents_lines > MAX_AGENTS_LINES:
            errors.append(
                f"AGENTS.md exceeds {MAX_AGENTS_LINES} lines ({agents_lines} lines)"
            )
    current_status = REPO_ROOT / "docs/status/current.md"
    if current_status.is_file():
        status_size = current_status.stat().st_size
        if status_size > MAX_CURRENT_STATUS_BYTES:
            errors.append(
                f"docs/status/current.md exceeds {MAX_CURRENT_STATUS_BYTES} bytes ({status_size} bytes)"
            )


def find_rule(rules: list[object], rule_type: str) -> dict[str, object] | None:
    for rule in rules:
        if isinstance(rule, dict) and rule.get("type") == rule_type:
            return rule
    return None


def check_ruleset_contract(errors: list[str]) -> None:
    path = REPO_ROOT / ".github/rulesets/master-protection.json"
    if not path.is_file():
        return
    try:
        ruleset = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError:
        return

    include = ruleset.get("conditions", {}).get("ref_name", {}).get("include", [])
    if include != ["refs/heads/master"]:
        errors.append("master ruleset must target only refs/heads/master")

    rules = ruleset.get("rules")
    if not isinstance(rules, list):
        errors.append("master ruleset must define a rules array")
        return

    for required_type in ("deletion", "non_fast_forward", "pull_request", "required_status_checks"):
        if find_rule(rules, required_type) is None:
            errors.append(f"master ruleset is missing rule: {required_type}")

    pull_request = find_rule(rules, "pull_request")
    if pull_request is not None:
        parameters = pull_request.get("parameters", {})
        if parameters.get("allowed_merge_methods") != ["merge", "rebase"]:
            errors.append("master ruleset must allow merge and rebase, in that order")
        if parameters.get("required_review_thread_resolution") is not True:
            errors.append("master ruleset must require review thread resolution")
        if parameters.get("required_approving_review_count") != 0:
            errors.append("single-maintainer baseline must require zero approvals")

    checks = find_rule(rules, "required_status_checks")
    if checks is not None:
        parameters = checks.get("parameters", {})
        contexts = [
            item.get("context")
            for item in parameters.get("required_status_checks", [])
            if isinstance(item, dict)
        ]
        if contexts != ["Candidate Quality"]:
            errors.append("master ruleset must require only the Candidate Quality context")
        if parameters.get("strict_required_status_checks_policy") is not True:
            errors.append("master ruleset must require the branch to be up to date")


def check_workflow_contract(errors: list[str]) -> None:
    path = REPO_ROOT / ".github/workflows/pr-check.yml"
    if not path.is_file():
        return
    text = path.read_text(encoding="utf-8")
    required_fragments = (
        "pull_request:",
        "workflow_dispatch:",
        "      - dev",
        "      - master",
        "name: Repo Hygiene",
        "name: Candidate Quality",
        "run: python3 -B scripts/test-contract-layout.py",
        "./scripts/check-repo.sh",
    )
    for fragment in required_fragments:
        if fragment not in text:
            errors.append(f"PR workflow is missing contract fragment: {fragment.strip()}")

    # This is a check of our fixed workflow layout, not a general YAML parser.
    jobs = dict(re.findall(r"^  ([a-z-]+):\n(.*?)(?=^  [a-z-]+:|\Z)", text, re.M | re.S))
    for job, body in jobs.items():
        if re.findall(r"^    runs-on: (.+)$", body, re.M) != ["ubuntu-24.04"]:
            errors.append(f"{job} must run on ubuntu-24.04 Linux amd64")

    layout_step = """\
      - name: Check repository layout
        shell: bash
        env:
          RADISH_LAYOUT_BASE: ${{ github.event.pull_request.base.sha }}
          RADISH_LAYOUT_HEAD: ${{ github.event.pull_request.head.sha }}
        run: |
          if [[ -n "$RADISH_LAYOUT_BASE" && -n "$RADISH_LAYOUT_HEAD" ]]; then
            bash .radish-layout/check.sh --range "$RADISH_LAYOUT_BASE" "$RADISH_LAYOUT_HEAD"
          fi
          bash .radish-layout/check.sh --audit
"""
    if layout_step not in jobs.get("repo-hygiene", ""):
        errors.append("Repo Hygiene must run the PR layout range check and unconditional audit")

    rust_steps = {
        "rust-quality": (
            "        run: cargo +1.97.1-x86_64-unknown-linux-gnu fmt --all --check\n",
            "        run: cargo +1.97.1-x86_64-unknown-linux-gnu clippy --workspace --all-targets --all-features --locked --offline -- -D warnings\n",
        ),
        "rust-tests": (
            "        env:\n"
            '          CARGO_PROFILE_TEST_OPT_LEVEL: "1"\n'
            '          CARGO_PROFILE_TEST_DEBUG_ASSERTIONS: "true"\n'
            '          CARGO_PROFILE_TEST_OVERFLOW_CHECKS: "true"\n'
            "        run: cargo +1.97.1-x86_64-unknown-linux-gnu test --workspace --all-targets --locked --offline\n",
        ),
    }
    for job, steps in rust_steps.items():
        body = jobs.get(job, "")
        for fragment in (
            "    timeout-minutes: 20\n",
            "        uses: ./.github/actions/setup-rust\n",
            "          ref: ${{ github.event.pull_request.head.sha || github.sha }}\n",
            *steps,
        ):
            if fragment not in body:
                errors.append(f"{job} is missing contract fragment: {fragment.strip()}")
        if re.search(r"^\s+(if|continue-on-error|needs):", body, re.M):
            errors.append(f"{job} must run independently without skip or failure suppression")

    aggregate = jobs.get("candidate-quality", "")
    for fragment in (
        "    if: always()\n",
        "    needs:\n      - repo-hygiene\n      - rust-quality\n      - rust-tests\n",
        '          if [[ "${REPO_HYGIENE_RESULT}" != "success" ||\n'
        '                "${RUST_QUALITY_RESULT}" != "success" ||\n'
        '                "${RUST_TESTS_RESULT}" != "success" ]]; then\n',
        "            exit 1\n",
    ):
        if fragment not in aggregate:
            errors.append(f"Candidate Quality is missing contract fragment: {fragment.strip()}")
    for job, variable in (
        ("repo-hygiene", "REPO_HYGIENE_RESULT"),
        ("rust-quality", "RUST_QUALITY_RESULT"),
        ("rust-tests", "RUST_TESTS_RESULT"),
    ):
        if f"          {variable}: ${{{{ needs.{job}.result }}}}\n" not in aggregate:
            errors.append(f"Candidate Quality must consume the actual {job} result")
    if "continue-on-error:" in text or re.search(r"^\s+push:", text, re.M):
        errors.append("PR workflow must not suppress failures or run on ordinary push")

    setup = REPO_ROOT / ".github/actions/setup-rust/action.yml"
    if setup.is_file():
        setup_text = setup.read_text(encoding="utf-8")
        for fragment in (
            'test "$(uname -s)" = Linux',
            'test "$(uname -m)" = x86_64',
            "RUSTUP_DIST_SERVER: https://static.rust-lang.org",
            "https://static.rust-lang.org/dist/channel-rust-1.97.1.toml",
            'rust["rustup_distribution"]["manifest"]["raw_sha256"]',
            "rustup toolchain install 1.97.1-x86_64-unknown-linux-gnu",
            "--profile minimal --component rustfmt --component clippy --no-self-update",
            "grep -Fx 'release: 1.97.1'",
            "grep -Fx 'host: x86_64-unknown-linux-gnu'",
            "cargo +1.97.1-x86_64-unknown-linux-gnu fetch --locked --target x86_64-unknown-linux-gnu",
        ):
            if fragment not in setup_text:
                errors.append(f"Rust setup is missing contract fragment: {fragment}")
    toolchain = REPO_ROOT / "rust-toolchain.toml"
    if toolchain.is_file() and toolchain.read_text(encoding="utf-8") != (
        '[toolchain]\nchannel = "1.97.1"\ncomponents = ["clippy", "rustfmt"]\nprofile = "minimal"\n'
    ):
        errors.append("Rust toolchain pin must match the reviewed macOS arm64 CI commands")


def check_benchmark_corpus(errors: list[str]) -> None:
    generator = REPO_ROOT / "scripts/generate-benchmark-corpus.py"
    if not generator.is_file():
        return

    result = subprocess.run(
        [sys.executable, str(generator), "--check"],
        cwd=REPO_ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        detail = (result.stdout + result.stderr).strip()
        errors.append(f"benchmark corpus check failed: {detail}")


def check_ir_vectors(errors: list[str]) -> None:
    for kind in ["type", "node", "contract", "document", "v02"]:
        result = subprocess.run(
            [sys.executable, str(REPO_ROOT / f"scripts/generate-ir-{kind}-vectors.py"), "--check"],
            cwd=REPO_ROOT,
            check=False,
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            detail = (result.stdout + result.stderr).strip()
            errors.append(f"IR {kind} identity vectors check failed: {detail}")


def check_p2_profile_review(errors: list[str]) -> None:
    result = subprocess.run(
        [sys.executable, str(REPO_ROOT / "scripts/generate-p2-profile-review.py"), "--check"],
        cwd=REPO_ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        detail = (result.stdout + result.stderr).strip()
        errors.append(f"P2 independent materials check failed: {detail}")


def check_p3_query_materials(errors: list[str]) -> None:
    for script in ["generate-p3-query-review.py", "generate-p3-query-vectors.py", "generate-p3-totality-vectors.py", "generate-p3-cardinality-vectors.py", "generate-p3-coverage-vectors.py", "generate-p3-effect-vectors.py", "generate-p3-origin-vectors.py", "generate-p4a-model-vectors.py"]:
        result = subprocess.run(
            [sys.executable, str(REPO_ROOT / "scripts" / script), "--check"],
            cwd=REPO_ROOT,
            check=False,
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            detail = (result.stdout + result.stderr).strip()
            errors.append(f"P3 materials check failed ({script}): {detail}")


def check_independent_check_contracts(errors: list[str]) -> None:
    generator = REPO_ROOT / "scripts/generate-independent-check-contracts.py"
    if not generator.is_file():
        return

    result = subprocess.run(
        [sys.executable, str(generator), "--check"],
        cwd=REPO_ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        detail = (result.stdout + result.stderr).strip()
        errors.append(f"independent check contracts failed: {detail}")

    for name, arguments in [
        ("generate-evidence-exchange-review.py", ["--check"]),
        ("test-evidence-exchange-review.py", []),
        ("test-evidence-exchange-result.py", []),
    ]:
        result = subprocess.run(
            [sys.executable, "-I", "-B", str(REPO_ROOT / "scripts" / name), *arguments],
            cwd=REPO_ROOT, check=False, capture_output=True, text=True,
        )
        if result.returncode != 0:
            errors.append(f"Evidence exchange review failed ({name}): {(result.stdout + result.stderr).strip()}")


def check_toolchain_adapter_identities(errors: list[str]) -> None:
    generator = REPO_ROOT / "scripts/generate-toolchain-adapter-identities.py"
    if not generator.is_file():
        return

    result = subprocess.run(
        [sys.executable, str(generator), "--check"],
        cwd=REPO_ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        detail = (result.stdout + result.stderr).strip()
        errors.append(f"toolchain adapter identities failed: {detail}")


def check_toolchain_payload_acceptance(errors: list[str]) -> None:
    generator = REPO_ROOT / "scripts/generate-toolchain-payload-acceptance.py"
    if not generator.is_file():
        return

    result = subprocess.run(
        [sys.executable, str(generator), "--check"],
        cwd=REPO_ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        detail = (result.stdout + result.stderr).strip()
        errors.append(f"toolchain payload acceptance failed: {detail}")


def check_checker_runtime_payloads(errors: list[str]) -> None:
    generator = REPO_ROOT / "scripts/generate-checker-runtime-payloads.py"
    if not generator.is_file():
        return

    result = subprocess.run(
        [sys.executable, str(generator), "--check"],
        cwd=REPO_ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        detail = (result.stdout + result.stderr).strip()
        errors.append(f"checker runtime payload registrations failed: {detail}")


def check_checker_runtime_launcher(errors: list[str]) -> None:
    checker = REPO_ROOT / "scripts/check-checker-runtime-launcher.py"
    if not checker.is_file():
        return

    result = subprocess.run(
        [sys.executable, str(checker)],
        cwd=REPO_ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        detail = (result.stdout + result.stderr).strip()
        errors.append(f"checker runtime launcher conformance failed: {detail}")


def check_source_inventory_tools(errors: list[str]) -> None:
    for name in ("check-source-tar-inventory.py", "check-debian-source-chain.py"):
        checker = REPO_ROOT / "scripts" / name
        if not checker.is_file():
            continue  # Required-file validation reports the missing entry.
        try:
            result = subprocess.run(
                [sys.executable, str(checker)], cwd=REPO_ROOT, check=False,
                capture_output=True, text=True, timeout=30,
            )
        except subprocess.TimeoutExpired:
            errors.append(f"{name} synthetic checks timed out")
            continue
        if result.returncode != 0:
            detail = (result.stdout + result.stderr).strip()
            errors.append(f"{name} synthetic checks failed: {detail}")


def check_pipeline_artifact_contracts(errors: list[str]) -> None:
    generator = REPO_ROOT / "scripts/generate-pipeline-artifact-contracts.py"
    if not generator.is_file():
        return

    result = subprocess.run(
        [sys.executable, str(generator), "--check"],
        cwd=REPO_ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        detail = (result.stdout + result.stderr).strip()
        errors.append(f"pipeline artifact contracts failed: {detail}")


def check_implementation_readiness(errors: list[str]) -> None:
    generator = REPO_ROOT / "scripts/generate-implementation-readiness.py"
    if not generator.is_file():
        return

    result = subprocess.run(
        [sys.executable, str(generator), "--check"],
        cwd=REPO_ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        detail = (result.stdout + result.stderr).strip()
        errors.append(f"implementation readiness contract failed: {detail}")


def check_execution_profile_contracts(errors: list[str]) -> None:
    generator = REPO_ROOT / "scripts/generate-execution-profile-contracts.py"
    if not generator.is_file():
        return

    result = subprocess.run(
        [sys.executable, str(generator), "--check"],
        cwd=REPO_ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        detail = (result.stdout + result.stderr).strip()
        errors.append(f"execution profile contracts failed: {detail}")


def check_checker_bundle_contracts(errors: list[str]) -> None:
    generator = REPO_ROOT / "scripts/generate-checker-bundle-contracts.py"
    if not generator.is_file():
        return

    result = subprocess.run(
        [sys.executable, str(generator), "--check"],
        cwd=REPO_ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        detail = (result.stdout + result.stderr).strip()
        errors.append(f"checker bundle contract failed: {detail}")


def sha256(path: Path) -> str:
    return "sha256:" + hashlib.sha256(path.read_bytes()).hexdigest()


def check_agent_experiment_registration(errors: list[str]) -> None:
    root = REPO_ROOT / "experiments/agent-representation-v0.1"
    path = root / "registration.json"
    digest_path = root / "registration.sha256"
    if not path.is_file() or not digest_path.is_file():
        return

    expected_line = f"{sha256(path).removeprefix('sha256:')}  registration.json\n"
    if digest_path.read_text(encoding="utf-8") != expected_line:
        errors.append("agent experiment registration.sha256 does not match registration.json")

    try:
        registration = json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError:
        return
    if not isinstance(registration, dict):
        errors.append("agent experiment registration must be a JSON object")
        return

    bindings = registration.get("bindings")
    if not isinstance(bindings, dict):
        errors.append("agent experiment registration must define bindings")
        return
    for name, binding in bindings.items():
        if not isinstance(binding, dict) or not isinstance(binding.get("path"), str):
            errors.append(f"agent experiment binding is invalid: {name}")
            continue
        bound_path = (REPO_ROOT / binding["path"]).resolve()
        try:
            bound_path.relative_to(REPO_ROOT)
        except ValueError:
            errors.append(f"agent experiment binding escapes repository: {name}")
            continue
        if not bound_path.is_file():
            errors.append(f"agent experiment binding is missing: {name}")
        elif sha256(bound_path) != binding.get("raw_sha256"):
            errors.append(f"agent experiment binding digest changed: {name}")

    models = registration.get("models", [])
    representations = registration.get("representations", [])
    tasks = registration.get("tasks", [])
    replicates = registration.get("replicates", [])
    schedule = registration.get("schedule", {})
    budgets = registration.get("budgets", {})
    if not all(
        isinstance(value, list)
        for value in (models, representations, tasks, replicates)
    ) or not isinstance(schedule, dict) or not isinstance(budgets, dict):
        errors.append("agent experiment design arrays or budget objects are invalid")
        return
    bundle_count = len(models) * len(representations) * len(tasks) * len(replicates)
    if (len(models), len(representations), len(tasks), len(replicates)) != (2, 3, 4, 3):
        errors.append("agent experiment must keep the registered 2x3x4x3 design")
    if schedule.get("bundle_count") != bundle_count or bundle_count != 72:
        errors.append("agent experiment bundle count is inconsistent")
    maximum_calls = bundle_count * budgets.get("maximum_calls_per_bundle", 0)
    if budgets.get("maximum_total_model_calls") != maximum_calls or maximum_calls != 432:
        errors.append("agent experiment model-call budget is inconsistent")
    if budgets.get("maximum_total_visible_input_tokens") != (
        maximum_calls * budgets.get("per_call_visible_input_tokens", 0)
    ):
        errors.append("agent experiment input-token budget is inconsistent")
    if budgets.get("maximum_total_visible_output_tokens") != (
        maximum_calls * budgets.get("per_call_visible_output_tokens", 0)
    ):
        errors.append("agent experiment output-token budget is inconsistent")

    corpus_binding = bindings.get("corpus", {})
    if not isinstance(corpus_binding, dict) or not isinstance(corpus_binding.get("path"), str):
        errors.append("agent experiment corpus binding is invalid")
        return
    corpus_path = REPO_ROOT / corpus_binding.get("path", "")
    if corpus_path.is_file():
        try:
            corpus = json.loads(corpus_path.read_text(encoding="utf-8"))
        except json.JSONDecodeError:
            corpus = {}
        if not isinstance(corpus, dict):
            corpus = {}
        corpus_tasks = [item.get("benchmark_id") for item in corpus.get("tasks", [])]
        if tasks != corpus_tasks:
            errors.append("agent experiment task list differs from the bound corpus")

    if registration.get("status") not in {"proposed", "accepted"}:
        errors.append("agent experiment registration has an invalid status")
    if registration.get("execution_lock", {}).get("required_before_benchmark_calls") is not True:
        errors.append("agent experiment must require an execution lock before model calls")


def check_diff(base_ref: str | None, errors: list[str]) -> None:
    commands = []
    if base_ref:
        if git("rev-parse", "--verify", base_ref, check=False).returncode != 0:
            errors.append(f"base ref does not resolve: {base_ref}")
            return
        commands.append(("diff", "--check", f"{base_ref}...HEAD"))
    else:
        commands.extend((("diff", "--check"), ("diff", "--cached", "--check")))

    for command in commands:
        result = git(*command, check=False)
        if result.returncode != 0:
            detail = (result.stdout + result.stderr).strip()
            errors.append(f"git {' '.join(command)} failed: {detail}")


def check_commit_messages(base_ref: str | None, errors: list[str]) -> None:
    if not base_ref:
        return
    result = git("log", "--format=%H%x09%s", f"{base_ref}...HEAD")
    for line in result.stdout.splitlines():
        commit, _, subject = line.partition("\t")
        if CONVENTIONAL_COMMIT.fullmatch(subject) or ALLOWED_MERGE_COMMIT.match(subject):
            continue
        errors.append(f"non-conventional commit subject: {commit[:12]} {subject}")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--base-ref",
        help="optional base commit/ref for PR diff, new document and commit-message checks",
    )
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    try:
        check_contract_layout(REPO_ROOT)
    except (OSError, ValueError) as exc:
        print(f"contract layout failed: {exc}", file=sys.stderr)
        return 1
    errors: list[str] = []
    paths = repository_files()

    check_required_files(errors)
    check_paths_and_sizes(paths, errors)
    check_text_files(paths, errors)
    check_json_files(paths, errors)
    check_markdown_links(REPO_ROOT, paths, errors)
    check_doc_frontmatter(new_doc_paths(paths, args.base_ref), errors)
    check_agent_files(errors)
    check_architecture_map(REPO_ROOT, errors)
    check_ruleset_contract(errors)
    check_workflow_contract(errors)
    check_benchmark_corpus(errors)
    check_ir_vectors(errors)
    check_p2_profile_review(errors)
    check_p3_query_materials(errors)
    check_independent_check_contracts(errors)
    check_toolchain_adapter_identities(errors)
    check_toolchain_payload_acceptance(errors)
    check_checker_runtime_payloads(errors)
    check_checker_runtime_launcher(errors)
    check_source_inventory_tools(errors)
    check_pipeline_artifact_contracts(errors)
    check_implementation_readiness(errors)
    check_execution_profile_contracts(errors)
    check_checker_bundle_contracts(errors)
    check_agent_experiment_registration(errors)
    check_diff(args.base_ref, errors)
    check_commit_messages(args.base_ref, errors)

    if errors:
        print("repository baseline failed:", file=sys.stderr)
        for error in errors:
            print(f"- {error}", file=sys.stderr)
        return 1

    print(f"repository baseline passed ({len(paths)} files checked)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
