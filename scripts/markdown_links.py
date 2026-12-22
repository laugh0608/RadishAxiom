"""Local Markdown links, GitHub-style ATX headings and explicit anchors."""

from __future__ import annotations

import html
import re
import unicodedata
from pathlib import Path
from urllib.parse import unquote

LINK = re.compile(r"!?\[([^\]]*)\]\(([^)\s]+)(?:\s+['\"][^'\"]*['\"])?\)")
FENCE = re.compile(r"^ {0,3}(`{3,}|~{3,})(.*)$")
CODE = re.compile(r"(?<!`)(`+)(?!`).*?(?<!`)\1(?!`)")
ANCHOR = re.compile(r"""<a\b[^>]*?\s(?:id|name)\s*=\s*["']([^"']+)["']""", re.I)
HEADING = re.compile(r"^ {0,3}#{1,6}[ \t]+(.+?)\s*$")
ERRATA = "docs/governance/link-errata.md"

# One occurrence per (source, target, fragment). Each needs a matching erratum.
JOIN = "docs/semantics/keyed-finite-table-semantics-v0.2.md"
REPLACEMENTS = {
    ("docs/evidence/p2-obligation-profile-review.md",
     "docs/adr/0016-core-semantic-slice-entry.md", "第二切片p2义务生成组件"): "第二切片p2-义务生成组件",
    ("docs/query/map-filter-join-query-v0.1.md", JOIN, "左查找连接"): "恰好一次等值连接",
    ("docs/query/p3-lookup-join-query-review.md", JOIN, "左查找连接"): "恰好一次等值连接",
    ("docs/records/2026-11-22-cvc5-no-poly-c1-acceptance.md",
     "docs/query/solver-cvc5-c0-input-selection.md", "精确获取范围与首错停止"): "单一-sdk-来源与精确选择",
}
# Immutable historical locations. Never fetch remotes or require local commit history.
SNAPSHOTS = {
    (f"docs/records/2026-09-{day:02}-closeout.md", "docs/status/current.md",
     f"明日事项2026-09-{day + 1:02}"): f"{commit}:docs/status/current.md#L{line}"
    for day, commit, line in (
        (6, "6556be42e8607134fca038ef0536a1a2486a5603", 35),
        (10, "d04b2259e55c4d38cb3c4bc35b2b83cf694d2803", 37),
        (12, "91bade1cb5dc777a31b8af8570f5865c5fe2a756", 37),
        (29, "e55570e44e64536e96eeed8392b5202eed2c9c7f", 41),
    )
}


def visible_lines(text: str) -> list[str]:
    """Blank out fenced code without shifting source lines."""
    lines = text.splitlines()
    fence = ""
    for index, line in enumerate(lines):
        marker = FENCE.match(line)
        if fence or marker:
            if not fence:
                fence = marker[1]
            elif marker and marker[1].startswith(fence) and not marker[2].strip():
                fence = ""
            lines[index] = ""
    return lines


def scan_markdown(lines: list[str]) -> tuple[set[str], str]:
    anchors, headings = set(), set()
    body = []
    for line in lines:
        visible = CODE.sub(" ", line)
        body.append(visible)
        anchors.update(ANCHOR.findall(visible))
        heading = HEADING.match(line)
        if heading:
            title = re.sub(r"\s+#+$", "", heading[1])
            title = re.sub(r"<[^>]+>", "", LINK.sub(r"\1", title))
            slug = "".join(
                "-" if c == " " else c for c in html.unescape(title).lower().strip()
                if c in " -_" or unicodedata.category(c)[0] in "LMN"
            )
            name = slug
            suffix = 0
            while name in headings:
                suffix += 1
                name = f"{slug}-{suffix}"
            headings.add(name)
    return anchors | headings, "\n".join(body)


def documented_exceptions(lines: list[str]) -> set[tuple[str, str, str]]:
    allowed = set()
    for line in lines:
        links = {m[2] for m in LINK.finditer(CODE.sub(" ", line))}
        for key in REPLACEMENTS.keys() | SNAPSHOTS.keys():
            source, target, fragment = key
            if f"../{source.removeprefix('docs/')}" not in links or f"`#{fragment}`" not in line:
                continue
            if key in SNAPSHOTS:
                if f"`{SNAPSHOTS[key]}`" in line:
                    allowed.add(key)
            else:
                # The normal link pass also checks the replacement destination.
                if f"../{target.removeprefix('docs/')}#{REPLACEMENTS[key]}" in links:
                    allowed.add(key)
    return allowed


def check_markdown_links(root: Path, paths: list[Path], errors: list[str]) -> None:
    docs = {}
    errata = []
    for path in paths:
        if not path.is_file() or path.suffix.lower() != ".md":
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue  # Reported by check_text_files.
        lines = visible_lines(text)
        if path == root / ERRATA:
            errata = lines
        docs[path] = scan_markdown(lines)

    allowed = documented_exceptions(errata)
    for path, (_, body) in docs.items():
        source = path.relative_to(root).as_posix()
        for match in LINK.finditer(body):
            url = match[2]
            if url.startswith(("/", "http://", "https://", "mailto:")):
                continue
            href, _, fragment = url.partition("#")
            target = unquote(href.partition("?")[0])
            resolved = (path.parent / target).resolve() if target else path
            number = body.count("\n", 0, match.start()) + 1
            location = f"{source}:{number}"
            try:
                rel = resolved.relative_to(root).as_posix()
            except ValueError:
                errors.append(f"relative link escapes repository: {location} -> {url}")
                continue
            if not resolved.exists():
                errors.append(f"broken relative link: {location} -> {url}")
                continue
            if not fragment or resolved.suffix.lower() != ".md":
                continue
            fragment = unquote(fragment)
            if resolved in docs and fragment in docs[resolved][0]:
                continue
            key = (source, rel, fragment)
            if key in allowed:
                allowed.remove(key)
            else:
                errors.append(f"broken Markdown fragment: {location} -> {url}")
