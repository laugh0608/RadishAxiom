#!/usr/bin/env python3
"""Offline regression tests for the documentation checks in check-repo.py."""

import importlib.util
import tempfile
import unittest
from pathlib import Path
from subprocess import CompletedProcess
from unittest.mock import patch

from markdown_links import ERRATA, check_markdown_links

spec = importlib.util.spec_from_file_location("repo", Path(__file__).with_name("check-repo.py"))
repo = importlib.util.module_from_spec(spec)
spec.loader.exec_module(repo)


class DocChecks(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        workspace = patch.object(repo, "REPO_ROOT", self.root)
        workspace.start()
        self.addCleanup(workspace.stop)

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        return path

    def links(self):
        errors = []
        check_markdown_links(self.root, list(self.root.rglob("*.md")), errors)
        return errors

    def test_local_and_cross_page(self):
        self.write("docs/a b.md", """## 第一节：`P2` 义务生成组件！
## X
## X
## X-1
<a name='手动'></a>
<a id="stable-id"></a>
[同页](#第一节p2-义务生成组件) [重复](#x-1) [冲突](#x-1-1)
""")
        self.write("README.md", """[手动](docs/a%20b.md#%E6%89%8B%E5%8A%A8)
[`稳定`](docs/a%20b.md?plain=1#stable-id "Title")
[外部](https://example.com/#outside)
""")
        self.assertEqual(self.links(), [])

    def test_code_is_not_navigation(self):
        self.write("doc.md", """````md
## Hidden
```
[example](missing.md)
````
~~~html
<a id="example"></a>
~~~
`[example](#missing)`
[bad](#hidden) [bad](#example)
""")
        errors = self.links()
        self.assertEqual(len(errors), 2)
        self.assertIn("doc.md:10 -> #hidden", errors[0])
        self.assertIn("doc.md:10 -> #example", errors[1])

    def test_existing_file_checks(self):
        self.write("doc.md", "[out](%2E%2E/missing.md#x) [broken](missing.md) [ok](code.rs#L10)")
        self.write("code.rs", "")
        errors = self.links()
        self.assertEqual(len(errors), 2)
        self.assertIn("escapes repository", errors[0])
        self.assertIn("broken relative link", errors[1])

    def test_single_exception_with_live_replacement(self):
        name = "map-filter-join-query-v0.1.md"
        link = "../semantics/keyed-finite-table-semantics-v0.2.md"
        broken = f"[旧]({link}#左查找连接)"
        source = self.write("docs/query/" + name, broken)
        target = self.write("docs/semantics/keyed-finite-table-semantics-v0.2.md", "## 恰好一次等值连接")
        self.assertEqual(len(self.links()), 1)
        row = f"[来源](../query/{name}) `#左查找连接` [新]({link}#恰好一次等值连接)"
        self.write(ERRATA, f"~~~\n{row}\n~~~")
        self.assertEqual(len(self.links()), 1)
        self.write(ERRATA, row)
        self.assertEqual(self.links(), [])
        target.write_text("## 其他", encoding="utf-8")
        self.assertIn(ERRATA, self.links()[0])
        target.write_text("## 恰好一次等值连接", encoding="utf-8")
        source.write_text(broken * 2, encoding="utf-8")
        self.write("docs/query/copy.md", broken)
        self.assertEqual(len(self.links()), 2)

    def test_historical_snapshot_without_git(self):
        name = "2026-09-06-closeout.md"
        anchor = "明日事项2026-09-07"
        self.write("docs/status/current.md", "## Today")
        self.write("docs/records/" + name, f"[旧](../status/current.md#{anchor})")
        sha = "6556be42e8607134fca038ef0536a1a2486a5603"
        row = f"[来源](../records/{name}) `#{anchor}` `{sha}:docs/status/current.md#L35`"
        self.write(ERRATA, row)
        self.assertEqual(self.links(), [])
        for bad in (row.replace("L35", "L350"), row.replace(sha, sha[:-1]), row.replace(anchor, "今天")):
            self.write(ERRATA, bad)
            self.assertEqual(len(self.links()), 1)

    def test_incremental_frontmatter(self):
        paths = [self.write("docs/" + name, "# Title") for name in (
            "old.md", "README.md", "generated/data.md", "third-party/vendor.md", "new.md",
        )]
        with patch.object(repo, "git", return_value=CompletedProcess([], 0, "docs/old.md\0")):
            new = repo.new_doc_paths(paths, None)
        self.assertEqual(new, {paths[-1]})
        for header in ("", "---\nstatus: done\n---", "---\nmaintenance: frozen"):
            self.write("docs/new.md", header)
            errors = []
            repo.check_doc_frontmatter(new, errors)
            self.assertEqual(len(errors), 1)
            self.assertIn("requires frontmatter with maintenance: docs/new.md", errors[0])
        self.write("docs/new.md", "---\nmaintenance: living\nstatus: blocked\nstatusNote: gate\n---")
        errors = []
        repo.check_doc_frontmatter(new, errors)
        self.assertEqual(errors, [])
        self.write("docs/old.md", "---\nmaintenance: no\nstatus: partial\n---")
        repo.check_doc_frontmatter(new, errors)
        self.assertEqual(len(errors), 2)

    def test_pr_predating_standard(self):
        old = self.root / "docs/legacy.md"
        new = self.root / "docs/topic.md"
        with patch.object(repo, "git", side_effect=[
            CompletedProcess([], 0, "base\n"), CompletedProcess([], 1),
            CompletedProcess([], 0, "migration\n"), CompletedProcess([], 0, "docs/legacy.md\0"),
        ]) as git:
            self.assertEqual(repo.new_doc_paths([new, old], "master"), {new})
            git.assert_called_with("ls-tree", "-r", "--name-only", "-z", "migration", "--", "docs")


if __name__ == "__main__":
    unittest.main()
