"""Exercise the scope of upper-directory accounting on a local synthetic fixture."""
import json
import tempfile
from pathlib import Path


def usage(directory):
    # The fixture is flat. Include the directory and count each device/inode once.
    blocks = {}
    for path in (directory, *directory.iterdir()):
        s = path.lstat()
        blocks[s.st_dev, s.st_ino] = s.st_blocks
    return {"bytes": sum(blocks.values()) * 512, "inodes": len(blocks)}


def review():
    with tempfile.TemporaryDirectory(prefix="axiom-l5-storage-") as temp:
        root = Path(temp)
        upper = root / "upper"
        metadata = root / "metadata"
        upper.mkdir()
        metadata.mkdir()

        def sample():
            return {"upper": usage(upper), "metadata": usage(metadata)}

        baseline = sample()
        (metadata / "state").write_bytes(b"m" * 4096)
        outside = sample()
        (upper / "empty").touch()
        empty = sample()
        transient = upper / "temporary"
        transient.write_bytes(b"w" * 8192)
        peak = sample()
        transient.unlink()
        final = sample()

    if outside["upper"] != baseline["upper"] or outside["metadata"]["inodes"] != 2:
        raise ValueError("metadata change was not isolated from the upper directory")
    if empty["upper"]["inodes"] != 2 or empty["metadata"] != outside["metadata"]:
        raise ValueError("empty file was not counted in the upper directory")
    if peak["upper"]["inodes"] != 3 or final["upper"]["inodes"] != 2:
        raise ValueError("transient file count mismatch")
    return {"scope": "synthetic-local-filesystem-only", "baseline": baseline,
            "metadata_write": outside, "empty_upper_file": empty,
            "transient_upper_file": peak, "after_unlink": final}


if __name__ == "__main__":
    print(json.dumps(review(), indent=2))
