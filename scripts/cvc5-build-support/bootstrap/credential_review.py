"""Read Darwin credentials as _raxcg0, then exec only the pinned path preflight."""

import ctypes
import grp
import hashlib
import json
import os
import pwd
import stat
import sys


ACCOUNT = "_raxcg0"
ACCOUNT_ID = 850
ROOT = "/private/var/db/radishaxiom/ax-b01-g0"
LAUNCHER = ROOT + "/boot/g0-first-boot"
LAUNCHER_SHA256 = "ae3391bb1639f4675fa1102f19a5290b0043780ed50b59c29604b764858a65f3"
Gid = ctypes.c_uint32
Uuid = ctypes.c_ubyte * 16


def group_call(function, capacity):
    function.argtypes = (ctypes.c_int, ctypes.POINTER(Gid))
    function.restype = ctypes.c_int
    buffer = (Gid * capacity)() if capacity else None
    ctypes.set_errno(0)
    count = function(capacity, buffer)
    error = ctypes.get_errno() if count < 0 else 0
    if capacity and count > capacity:
        raise ValueError("group vector exceeds supplied capacity")
    groups = list(buffer[:count]) if capacity and count >= 0 else None
    return {"count": count, "errno": error, "groups": groups}


def group_vector(function):
    count = group_call(function, 0)["count"]
    if not 0 <= count <= 256:
        raise ValueError(f"group vector size outside review bounds: {count}")
    result = group_call(function, max(count, 1))
    if result["count"] != count:
        raise ValueError(f"group vector changed or read failed: {result}")
    return result["groups"]


def admin_membership(lib, uid, admin_gid):
    user_uuid, group_uuid = Uuid(), Uuid()
    for lookup, value, output in ((lib.mbr_uid_to_uuid, uid, user_uuid),
                                  (lib.mbr_gid_to_uuid, admin_gid, group_uuid)):
        lookup.argtypes = (Gid, ctypes.POINTER(ctypes.c_ubyte))
        lookup.restype = ctypes.c_int
        error = lookup(value, output)
        if error:
            raise ValueError(f"membership identity lookup failed: {error}")
    member = ctypes.c_int(-1)
    lib.mbr_check_membership.argtypes = (ctypes.POINTER(ctypes.c_ubyte),
                                         ctypes.POINTER(ctypes.c_ubyte), ctypes.POINTER(ctypes.c_int))
    lib.mbr_check_membership.restype = ctypes.c_int
    error = lib.mbr_check_membership(user_uuid, group_uuid, ctypes.byref(member))
    if error or member.value not in (0, 1):
        raise ValueError(f"admin membership lookup failed: {error}")
    return bool(member.value)


def review():
    ids = {"uid": os.getuid(), "euid": os.geteuid(), "gid": os.getgid(), "egid": os.getegid()}
    if ids["uid"] != ACCOUNT_ID or ids["euid"] != ACCOUNT_ID:
        raise ValueError("requires the dedicated real and effective UID")
    user = pwd.getpwnam(ACCOUNT)
    group = grp.getgrnam(ACCOUNT)
    admin_gid = grp.getgrnam("admin").gr_gid
    lib = ctypes.CDLL("/usr/lib/libSystem.B.dylib", use_errno=True)
    small = group_call(lib.getgroups, 2)  # Same symbol and capacity as protectedPaths.
    process_groups = group_vector(lib.getgroups)
    defaults = group_vector(getattr(lib, "getgroups$DARWIN_EXTSN"))
    is_admin = admin_membership(lib, user.pw_uid, admin_gid)
    checks = {
        "dedicated_account": user.pw_uid == ACCOUNT_ID and user.pw_shell == "/usr/bin/false",
        "primary_group": user.pw_gid == group.gr_gid == ACCOUNT_ID,
        "uid": ids["uid"] == user.pw_uid, "euid": ids["euid"] == user.pw_uid,
        "gid": ids["gid"] == user.pw_gid, "egid": ids["egid"] == user.pw_gid,
        "supplementary": small["count"] == 0 or small["groups"] == [user.pw_gid],
    }
    print(json.dumps({"ids": ids, "checks": checks, "getgroups_2": small,
                      "process_groups": process_groups, "account_default_groups": defaults,
                      "account_is_admin": is_admin}), flush=True)
    if not all(value for key, value in checks.items() if key != "supplementary"):
        raise ValueError("dedicated account or primary identity mismatch")
    if is_admin or admin_gid in process_groups:
        raise ValueError("admin membership present")

    protected = [ROOT, ROOT + "/boot", LAUNCHER, ROOT + "/boot/Image", ROOT + "/boot/initramfs.cpio.gz"]
    writable = [path for path in protected if os.access(path, os.W_OK, effective_ids=True)]
    records_access = os.access(ROOT + "/records", os.W_OK | os.X_OK, effective_ids=True)
    fd = os.open(LAUNCHER, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as source:
        st = os.fstat(source.fileno())
        if (st.st_mode, st.st_uid, st.st_gid, st.st_nlink, st.st_size) != (
            stat.S_IFREG | 0o555, 0, 0, 1, 81728
        ):
            raise ValueError("launcher metadata mismatch")
        digest = hashlib.sha256(source.read(81729)).hexdigest()
    print(json.dumps({"writable_protected_paths": writable, "records_write_search": records_access,
                      "launcher_sha256": digest}), flush=True)
    if writable or not records_access or digest != LAUNCHER_SHA256:
        raise ValueError("path access or launcher digest mismatch")
    # A supplementary-group mismatch is an observed negative case for the signed checker.
    os.execve(LAUNCHER, [LAUNCHER, "--preflight-paths"], {"PATH": "/usr/bin:/bin", "LC_ALL": "C"})


if __name__ == "__main__":
    try:
        review()
    except (KeyError, OSError, ValueError) as exc:
        print(f"credential review stopped before exec: {exc}", file=sys.stderr)
        sys.exit(2)
