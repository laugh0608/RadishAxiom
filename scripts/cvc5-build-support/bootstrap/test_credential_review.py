"""Synthetic Darwin ABI cases that the observed equal group vectors cannot distinguish."""

import ctypes
import errno
import io
import json
import unittest
from contextlib import redirect_stdout
from types import SimpleNamespace
from unittest.mock import patch

import credential_review as review


def groups_function(values):
    def read(capacity, output):
        if capacity == 0:
            return len(values)
        if capacity < len(values):
            ctypes.set_errno(errno.EINVAL)
            return -1
        for index, value in enumerate(values):
            output[index] = value
        return len(values)
    return read


class CredentialReviewTests(unittest.TestCase):
    def observation(self, process_groups, defaults):
        lib = SimpleNamespace(getgroups=groups_function(process_groups))
        setattr(lib, "getgroups$DARWIN_EXTSN", groups_function(defaults))
        account = SimpleNamespace(pw_uid=850, pw_gid=850, pw_shell="/usr/bin/false")
        output = io.StringIO()
        with patch.multiple(review.os, getuid=lambda: 850, geteuid=lambda: 850,
                            getgid=lambda: 850, getegid=lambda: 850), \
             patch.object(review.pwd, "getpwnam", return_value=account), \
             patch.object(review.grp, "getgrnam", side_effect=lambda name: SimpleNamespace(
                 gr_gid=850 if name == review.ACCOUNT else 80)), \
             patch.object(review.ctypes, "CDLL", return_value=lib), \
             patch.object(review, "admin_membership", return_value=True), \
             patch.object(review.os, "execve") as execute, redirect_stdout(output):
            with self.assertRaisesRegex(ValueError, "admin membership present"):
                review.review()
            execute.assert_not_called()
        return json.loads(output.getvalue())

    def test_process_vector_is_independent_of_account_defaults(self):
        for process, defaults, valid in (([], [850, 12], True), ([850], [850, 12], True),
                                         ([12], [850], False), ([850, 12], [850], False)):
            with self.subTest(process=process, defaults=defaults):
                result = self.observation(process, defaults)
                self.assertEqual(result["process_groups"], process)
                self.assertEqual(result["account_default_groups"], defaults)
                self.assertEqual(result["checks"]["supplementary"], valid)

    def test_small_buffer_preserves_failure_and_full_vector(self):
        result = self.observation([850, 12, 61], [850])
        self.assertEqual(result["getgroups_2"], {"count": -1, "errno": errno.EINVAL, "groups": None})
        self.assertEqual(result["process_groups"], [850, 12, 61])
        self.assertFalse(result["checks"]["supplementary"])


if __name__ == "__main__":
    unittest.main()
