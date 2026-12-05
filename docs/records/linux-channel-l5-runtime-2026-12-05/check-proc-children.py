"""Replay the proc directory entry check on the pinned OrbStack arm64 Image."""
import argparse
import hashlib
import json
import struct
from pathlib import Path

IMAGE_BYTES = 32_700_424
IMAGE_SHA256 = "e81637c1d33b70a6fb058daff73dbe1d3220e28cc17551ead0bca2da7febfa89"
# File offsets in this Image only. pid_entry layout comes from its BTF.
THREAD_TABLE = 20_687_744
PROCESS_TABLE = 20_695_168
FDINFO_STRING = 22_622_183
ENTRY = struct.Struct("<QIH2xQQQ")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def review(path):
    with path.open("rb") as stream:
        image = stream.read(IMAGE_BYTES + 1)
    require(len(image) == IMAGE_BYTES and hashlib.sha256(image).hexdigest() == IMAGE_SHA256,
            "unexpected OrbStack kernel Image")
    fdinfo_ref = ENTRY.unpack_from(image, THREAD_TABLE + ENTRY.size)[0]

    def entry(table, index, expected_name):
        ref, length, mode, iop, fop, op = ENTRY.unpack_from(image, table + index * ENTRY.size)
        offset = FDINFO_STRING + (ref - fdinfo_ref)
        require(length == len(expected_name) and 0 <= offset < len(image) - length
                and image[offset:offset + length + 1] == expected_name.encode("ascii") + b"\0",
                f"proc table row {index + 1}: expected {expected_name}")
        return mode, iop, fop, op

    for table, prefix in ((THREAD_TABLE, ("fd", "fdinfo", "ns")),
                          (PROCESS_TABLE, ("task", "fd", "map_files", "fdinfo", "ns"))):
        for index, name in enumerate(prefix):
            entry(table, index, name)
    # Compare the same portion of both tables to distinguish /task/<tid>.
    for table, first, names in ((THREAD_TABLE, 14, ("statm", "maps", "children", "mem")),
                                (PROCESS_TABLE, 18, ("statm", "maps", "mem"))):
        for index, name in enumerate(names, first):
            entry(table, index, name)
    mode, iop, fop, op = entry(THREAD_TABLE, 16, "children")
    require(mode == 0o100444 and iop == 0 and fop != 0 and op == 0, "unexpected REG entry")
    return {"image_sha256": IMAGE_SHA256, "thread_entry": "children", "one_based_row": 17,
            "mode": format(mode, "06o"), "file_operations_present": True,
            "scope": "installed-image-only", "instance_open_checked": False}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("image", type=Path)
    print(json.dumps(review(parser.parse_args().image), indent=2))
