"""旧生成器、规范和清单按原路径绑定。新契约只使用领域 / 版本目录。"""

import os
import re
from pathlib import Path

# 不为后续版本自动生成别名。逐项退场前先核对冻结的路径与来源摘要。
VERSIONS = (
    "checker-runtime-payloads/v0.1",
    "core-empty-effects/v0.1",
    "core-field-origin/v0.1",
    "execution-profiles/v0.1",
    "implementation-readiness/v0.1",
    "independent-check/v0.1",
    "ir-derived-obligations/v0.2",
    "keyed-finite-table-checker-bundles/v0.1",
    "map-filter-query/v0.1",
    "map-filter-query/v0.2",
    "map-filter-query/v0.3",
    "map-filter-query/v0.4",
    "pipeline-artifacts/v0.1",
    "pipeline-artifacts/v0.2",
    "solver-model/v0.1",
    "toolchain-adapters/v0.1",
    "toolchain-payload-acceptance/v0.1",
)
ALIASES = {"contracts/" + target.replace("/", "-"): target for target in VERSIONS}


def check_contract_layout(root: Path) -> None:
    contracts = root / "contracts"
    if contracts.is_symlink() or not contracts.is_dir():
        raise ValueError("expected a regular contracts directory")
    for entry in contracts.iterdir():
        if entry.is_symlink() or re.search(r"-v\d+\.\d+", entry.name):
            if entry.relative_to(root).as_posix() not in ALIASES:
                raise ValueError(f"unexpected flat contract or alias: {entry.name}")
    for path, target in ALIASES.items():
        alias = root / path
        if not alias.is_symlink() or os.readlink(alias) != target:
            raise ValueError(f"expected relative contract link: {path} -> {target}")
        directory = contracts / target
        if directory.parent.is_symlink() or directory.is_symlink() or not directory.is_dir():
            raise ValueError(f"expected regular contract directory: {target}")
