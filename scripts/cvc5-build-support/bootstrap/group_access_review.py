"""Compare actual Darwin group-only file opens before the fixed G0 path preflight."""

import ctypes
import errno
import json
import os
import runpy
import stat
import sys


ROOT = "/private/var/db/radishaxiom/ax-b01-g0"
DIRECTORY = ROOT + "/identity-review"
PRIMARY = 850
EXTRA = (12, 61, 701, 100)
OPEN_FLAGS = os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC


def group_file(gid):
    path = f"{DIRECTORY}/group-{gid}"
    expected = os.lstat(path)
    if (expected.st_mode, expected.st_uid, expected.st_gid, expected.st_nlink, expected.st_size) != (
            stat.S_IFREG | 0o040, 0, gid, 1, 0):
        raise ValueError(f"group-{gid} metadata mismatch")
    try:
        fd = os.open(path, OPEN_FLAGS | os.O_RDONLY)
    except OSError as exc:
        if exc.errno != errno.EACCES:
            raise
        result = "EACCES"
    else:
        try:
            if not os.path.samestat(expected, os.fstat(fd)):
                raise ValueError(f"group-{gid} identity changed")
            result = "opened"
        finally:
            os.close(fd)
    return {"gid": gid, "dev": expected.st_dev, "ino": expected.st_ino, "read": result}


def review(mode):
    ids = (os.getuid(), os.geteuid(), os.getgid(), os.getegid())
    if mode not in ("--baseline", "--preflight") or ids != (PRIMARY,) * 4:
        raise ValueError("requires a review mode and four dedicated IDs")
    credentials = runpy.run_path(DIRECTORY + "/credential_review.py")
    lib = ctypes.CDLL("/usr/lib/libSystem.B.dylib", use_errno=True)
    process = credentials["group_vector"](lib.getgroups)
    defaults = credentials["group_vector"](getattr(lib, "getgroups$DARWIN_EXTSN"))
    files = [group_file(gid) for gid in (PRIMARY, *EXTRA)]
    print(json.dumps({"mode": mode, "pid": os.getpid(), "ids": ids, "process_groups": process,
                      "account_default_groups": defaults, "group_files": files}), flush=True)
    baseline = mode == "--baseline"
    expected = sorted((PRIMARY, *EXTRA))
    if sorted(defaults) != expected or (baseline and sorted(process) != expected):
        raise ValueError("account defaults or baseline process groups changed")
    if not baseline and process not in ([], [PRIMARY]):
        raise ValueError("dedicated process still has supplementary groups")
    for row in files:
        wanted = "opened" if baseline or row["gid"] == PRIMARY else "EACCES"
        if row["read"] != wanted:
            raise ValueError(f"group-{row['gid']} expected {wanted}, observed {row['read']}")
    if baseline:
        return
    for name in ("g0-first-boot", "Image", "initramfs.cpio.gz"):
        try:
            fd = os.open(f"{ROOT}/boot/{name}", OPEN_FLAGS | os.O_WRONLY)
        except OSError as exc:
            if exc.errno != errno.EACCES:
                raise
        else:
            os.close(fd)
            raise ValueError(f"protected boot file permits a write open: {name}")
    print("three protected boot files: write open denied (EACCES)", flush=True)
    credentials["review"]()  # Same PID, then exec the original launcher with --preflight-paths.


if __name__ == "__main__":
    try:
        if len(sys.argv) != 2:
            raise ValueError("expected one review mode")
        review(sys.argv[1])
    except (KeyError, OSError, ValueError) as exc:
        print(f"group access review stopped: {exc}", file=sys.stderr)
        sys.exit(2)
