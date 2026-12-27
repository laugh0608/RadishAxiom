import errno
import io
import json
import stat
import unittest
from contextlib import ExitStack, redirect_stdout
from types import SimpleNamespace
from unittest.mock import Mock, patch

import group_access_review as access


class GroupFileTests(unittest.TestCase):
    def test_opened_file_must_match_the_sample_inode(self):
        metadata = SimpleNamespace(st_mode=stat.S_IFREG | 0o040, st_uid=0, st_gid=850,
                                   st_nlink=1, st_size=0, st_dev=2, st_ino=43)
        with patch.object(access.os, "lstat", return_value=metadata), \
             patch.object(access.os, "open", return_value=7) as opening, \
             patch.object(access.os, "fstat", return_value=metadata) as fstat, \
             patch.object(access.os, "close") as close:
            self.assertEqual(access.group_file(850)["read"], "opened")
            opening.assert_called_once_with(access.DIRECTORY + "/group-850", access.OPEN_FLAGS | access.os.O_RDONLY)
            fstat.return_value = SimpleNamespace(st_dev=2, st_ino=44)
            with self.assertRaisesRegex(ValueError, "identity changed"):
                access.group_file(850)
            self.assertEqual(close.call_count, 2)

    def test_only_eacces_is_a_group_read_denial(self):
        metadata = SimpleNamespace(st_mode=stat.S_IFREG | 0o040, st_uid=0, st_gid=12,
                                   st_nlink=1, st_size=0, st_dev=2, st_ino=43)
        with patch.object(access.os, "lstat", return_value=metadata), \
             patch.object(access.os, "open") as opening:
            opening.side_effect = PermissionError(errno.EACCES, "denied")
            self.assertEqual(access.group_file(12), {"gid": 12, "dev": 2, "ino": 43, "read": "EACCES"})
            for error in (errno.ENOENT, errno.EPERM, errno.ELOOP, errno.EIO):
                opening.side_effect = OSError(error, "failed")
                with self.subTest(error=error), self.assertRaises(OSError):
                    access.group_file(12)
            metadata.st_mode = stat.S_IFLNK | 0o040
            opening.reset_mock()
            with self.assertRaisesRegex(ValueError, "metadata mismatch"):
                access.group_file(12)
            opening.assert_not_called()


class AccessReviewTests(unittest.TestCase):
    def setUp(self):
        contexts = ExitStack()
        self.addCleanup(contexts.close)
        stack = contexts.enter_context
        stack(patch.multiple(access.os, getuid=lambda: 850, geteuid=lambda: 850,
                             getgid=lambda: 850, getegid=lambda: 850))
        lib = Mock()
        setattr(lib, "getgroups$DARWIN_EXTSN", Mock())
        stack(patch.object(access.ctypes, "CDLL", return_value=lib))
        self.groups = Mock()
        self.handoff = Mock()
        stack(patch.object(access.runpy, "run_path", return_value={
            "group_vector": self.groups, "review": self.handoff}))
        self.files = stack(patch.object(access, "group_file"))
        self.write_open = stack(patch.object(access.os, "open", side_effect=PermissionError(errno.EACCES, "denied")))
        self.output = stack(redirect_stdout(io.StringIO()))

    def configure(self, process, readable, defaults=(850, 12, 61, 701, 100)):
        self.groups.side_effect = [list(process), list(defaults)]
        self.files.side_effect = lambda gid: {"gid": gid, "dev": 1, "ino": gid,
                                             "read": "opened" if gid in readable else "EACCES"}

    def test_baseline_reads_every_fixture_and_stops(self):
        all_groups = (850, 12, 61, 701, 100)
        self.configure(all_groups, all_groups)
        access.review("--baseline")
        row = json.loads(self.output.getvalue())
        self.assertEqual([f["gid"] for f in row["group_files"]], list(all_groups))
        self.write_open.assert_not_called()
        self.handoff.assert_not_called()

    def test_baseline_denial_invalidates_comparison(self):
        self.configure((850, 12, 61, 701, 100), {850, 12, 61, 100})
        with self.assertRaisesRegex(ValueError, "group-701 expected opened"):
            access.review("--baseline")
        self.handoff.assert_not_called()

    def test_candidate_requires_four_real_denials_and_three_protected_write_denials(self):
        self.configure([850], {850})
        access.review("--preflight")
        self.handoff.assert_called_once_with()
        self.assertEqual(self.write_open.call_count, 3)
        for call in self.write_open.call_args_list:
            self.assertEqual(call.args[1], access.OPEN_FLAGS | access.os.O_WRONLY)

    def test_failed_candidate_never_reaches_handoff(self):
        for process, readable, message in (([850], {850, 12}, "group-12 expected EACCES"),
                                           ([], set(), "group-850 expected opened"),
                                           ([850, 61], {850}, "still has supplementary groups")):
            with self.subTest(process=process, readable=readable):
                self.configure(process, readable)
                with self.assertRaisesRegex(ValueError, message):
                    access.review("--preflight")
                self.handoff.assert_not_called()

    def test_unexpected_protected_write_open_stops_without_writing(self):
        self.configure([], {850})
        self.write_open.side_effect = None
        self.write_open.return_value = 42
        with patch.object(access.os, "close") as close, self.assertRaisesRegex(ValueError, "permits a write open"):
            access.review("--preflight")
        close.assert_called_once_with(42)
        self.handoff.assert_not_called()


if __name__ == "__main__":
    unittest.main()
