"""Validate the embedded navigation data in the offline project architecture map."""

from __future__ import annotations

import json
import re
from datetime import date
from pathlib import Path


def check_architecture_map(root: Path, errors: list[str]) -> None:
    path = root / "docs/architecture/architecture-map.html"
    try:
        blocks = re.findall(
            r'<script id="map-data" type="application/json">(.*?)</script>',
            path.read_text(encoding="utf-8"),
            re.DOTALL,
        )
        if len(blocks) != 1:
            raise ValueError("expected one map-data JSON block")
        data = json.loads(blocks[0])
        current = (root / "docs/status/current.md").read_text(encoding="utf-8")
        baseline = re.search(r"^更新日期：(\d{4}-\d{2}-\d{2})", current, re.MULTILINE)
        if not baseline or data["statusDate"] != baseline[1]:
            raise ValueError("review the map against the update date in docs/status/current.md")
        if date.fromisoformat(data["reviewed"]) < date.fromisoformat(data["statusDate"]):
            raise ValueError("reviewed predates the status baseline")
        states = data["states"]
        if not isinstance(states, dict) or not states:
            raise ValueError("missing status definitions")
        for name, definition in states.items():
            if not name or not isinstance(definition, list) or len(definition) != 2 or not all(
                isinstance(item, str) and item.strip() for item in definition
            ):
                raise ValueError(f"invalid definition for state {name!r}")
        validate_nodes(root, data["nodes"], states, data["focus"], data["overview"])
    except (OSError, KeyError, TypeError, ValueError) as exc:
        errors.append(f"architecture map: {exc}")


def validate_nodes(root: Path, nodes: list, states: dict, focus: list, overview: list) -> None:
    parents: dict[str, str] = {}
    sources: set[Path] = set()
    if not isinstance(nodes, list) or not nodes:
        raise ValueError("expected at least one node")
    for node in nodes:
        node_id = node["id"]
        if not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", node_id) or node_id in parents:
            raise ValueError(f"invalid or duplicate node ID {node_id!r}")
        for field in ("title", "stage", "note"):
            if not isinstance(node[field], str) or not node[field].strip():
                raise ValueError(f"{node_id}: empty {field}")
        if node["status"] not in states or not isinstance(node["parent"], str):
            raise ValueError(f"{node_id}: unknown status or invalid parent")
        parents[node_id] = node["parent"]
        if not isinstance(node["sources"], list) or not node["sources"]:
            raise ValueError(f"{node_id}: expected at least one source")
        for source in node["sources"]:
            target = (root / source).resolve()
            if Path(source).is_absolute() or not target.is_relative_to(root) or not target.is_file():
                raise ValueError(f"{node_id}: missing or non-repository source {source!r}")
            sources.add(target)

    if list(parents.values()).count("") != 1:
        raise ValueError("expected exactly one root")
    for node in nodes:
        node_id = node["id"]
        seen: set[str] = set()
        ancestor = node_id
        while ancestor:
            if ancestor in seen or ancestor not in parents:
                raise ValueError(f"{node_id}: broken or cyclic parent chain at {ancestor!r}")
            seen.add(ancestor)
            ancestor = parents[ancestor]
        upstream = node["upstream"]
        if not isinstance(upstream, list) or len(upstream) != len(set(upstream)) or any(
            ref == node_id or ref not in parents for ref in upstream
        ):
            raise ValueError(f"{node_id}: invalid upstream references")
    if not isinstance(focus, list) or any(ref not in parents for ref in focus):
        raise ValueError("invalid current-focus references")
    if not isinstance(overview, list) or any(ref not in parents for ref in overview):
        raise ValueError("invalid overview references")
    root_id = next(node_id for node_id, parent in parents.items() if not parent)
    top_level = {node_id for node_id, parent in parents.items() if parent == root_id}
    preview_parents = [parents[ref] for ref in overview]
    if len(preview_parents) != len(set(preview_parents)) or not set(preview_parents) <= top_level:
        raise ValueError("overview entries must represent distinct top-level branches")
    for manifest in sorted(root.glob("crates/*/Cargo.toml")):
        if not any(path.is_relative_to(manifest.parent) for path in sources):
            raise ValueError(f"missing module source for {manifest.parent.name}")
