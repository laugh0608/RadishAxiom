"""Exercise the pinned contract links and isolated copy without invoking generators."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from contract_layout import ALIASES, check_contract_layout
import p3_review_workspace as review


class ContractLayoutTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.files = list(ALIASES)
        for path, target in ALIASES.items():
            folder = self.root / "contracts" / target
            folder.mkdir(parents=True)
            sample = folder / "sample"
            sample.write_text(target, encoding="utf-8")
            self.files.append(sample.relative_to(self.root).as_posix())
            (self.root / path).symlink_to(target, target_is_directory=True)
        self.alias = self.root / "contracts/map-filter-query-v0.1"

    def workspace(self):
        paths = "\0".join(self.files).encode() + b"\0"
        root = patch.object(review, "ROOT", self.root)
        listing = patch.object(review.subprocess, "check_output", return_value=paths)
        root.start()
        listing.start()
        self.addCleanup(root.stop)
        self.addCleanup(listing.stop)
        return review.workspace()

    def test_copy_preserves_paths_without_referencing_original(self):
        with self.workspace() as tmp:
            for path, target in ALIASES.items():
                sample = tmp / path / "sample"
                self.assertEqual(sample.resolve(), tmp / "contracts" / target / "sample")
                self.assertEqual(sample.read_text(encoding="utf-8"), target)

    def test_alias_requires_exact_relative_target(self):
        self.alias.unlink()
        with self.assertRaises(ValueError):
            check_contract_layout(self.root)
        for target in ("map-filter-query/v0.2", self.root / "contracts/map-filter-query/v0.1"):
            with self.subTest(target=target):
                self.alias.symlink_to(target, target_is_directory=True)
                with self.assertRaises(ValueError):
                    check_contract_layout(self.root)
                self.alias.unlink()

    def test_redirected_domain_is_not_a_regular_directory(self):
        domain = self.root / "contracts/map-filter-query"
        domain.rename(self.root / "other")
        domain.symlink_to("../other", target_is_directory=True)
        with self.assertRaises(ValueError):
            check_contract_layout(self.root)

    def test_no_new_flat_versions(self):
        (self.root / "contracts/map-filter-query-v0.5").mkdir()
        with self.assertRaises(ValueError):
            check_contract_layout(self.root)

    def test_unregistered_link_still_blocks_copy(self):
        extra = "contracts/map-filter-query/v0.1/extra"
        (self.root / extra).symlink_to("sample")
        self.files.append(extra)
        with self.assertRaises(ValueError), self.workspace():
            self.fail("unexpected link copied")


if __name__ == "__main__":
    unittest.main()
