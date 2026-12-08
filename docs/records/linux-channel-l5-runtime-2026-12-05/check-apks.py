"""Offline replay for Alpine 3.23.5 APK v2 packages and the fixed signed rootfs."""
import argparse
import base64
import hashlib
import io
import json
from pathlib import Path
import subprocess
import tarfile
import tempfile
import zlib


ROOTFS = "d9a77cb31f715c56afa4f0a5aa42c04cfde813b70ad74a64725902b09c29a6cc"
INDEX_SHA256 = "cd2c47656f60578a8b7bdbbbe46a6d2b76b5d7299b5c7560261c29d36715189f"
KEY = "alpine-devel@lists.alpinelinux.org-616ae350.rsa.pub"
KEY_SHA256 = "d11f6b21c61b4274e182eb888883a8ba8acdbf820dcc7a6d82a7d9fc2fd2836d"
PACKAGES = {
    "busybox-1.37.0-r30.apk": (
        "d3c919f1f142e41ba83c7dbcc392388f23f840dda6867719e660ebb9cc681254", ["bin/busybox"]),
    "busybox-binsh-1.37.0-r30.apk": (
        "311c832f7b05a545b8d18dbddff23b1d6d0c6085970735398064f91ed55cd575", ["bin/sh"]),
    "musl-1.2.5-r23.apk": (
        "6a3edd924ead1fad88a69e28c5775809af3026b322f58428001cd02fedc5299e",
        ["lib/ld-musl-aarch64.so.1", "lib/libc.musl-aarch64.so.1"]),
}


def require(value, reason):
    if not value:
        raise ValueError(reason)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def pinned(path, digest, limit):
    with path.open("rb") as f:
        data = f.read(limit + 1)
    require(len(data) <= limit and sha256(data) == digest, f"input length or digest: {path}")
    return data


def segments(raw, count, data_limit=4 * 1024 * 1024):
    result = []
    for i in range(count):
        decoder = zlib.decompressobj(31)
        content = decoder.decompress(raw, data_limit if i == count - 1 else 4 * 1024 * 1024)
        require(decoder.eof, "gzip member truncated or too large")
        end = len(raw) - len(decoder.unused_data)
        result.append((raw[:end], content))
        raw = decoder.unused_data
    require(not raw, "unexpected trailing gzip data")
    return result


def verify(raw, key, signature):
    return subprocess.run(
        ["openssl", "dgst", "-sha1", "-verify", str(key), "-signature", str(signature)],
        input=raw, capture_output=True, check=False)


def tar_field(archive, name):
    member = archive.getmember(name)
    if member.issym():
        return {"link": member.linkname}
    require(member.isfile(), f"unexpected member type: {name}")
    return {"bytes": member.size, "sha256": sha256(archive.extractfile(member).read())}


def check_signature(sig_tar, signed, tmp, label):
    with tarfile.open(fileobj=io.BytesIO(sig_tar), mode="r:") as sig:
        expected = ".SIGN.RSA." + KEY
        require(sig.getnames() == [expected], "unexpected signature")
        sig_path = tmp / "signature"
        sig_path.write_bytes(sig.extractfile(expected).read())
    key = tmp / "release.pub"
    verified = verify(signed, key, sig_path)
    require(verified.returncode == 0, f"{label}: {verified.stderr.decode(errors='replace')}")
    altered = bytes([signed[0] ^ 1]) + signed[1:]
    negative = verify(altered, key, sig_path)
    require(negative.returncode == 1 and b"verification failure" in
            (negative.stdout + negative.stderr).lower(), "altered stream did not fail verification")


def check_index(path, tmp):
    (_, signature), (signed, index_tar) = segments(pinned(path, INDEX_SHA256, 65536), 2)
    check_signature(signature, signed, tmp, path.name)
    with tarfile.open(fileobj=io.BytesIO(index_tar), mode="r:") as index:
        return index.extractfile("APKINDEX").read().decode()


def signed_package(package, label, tmp, data_limit=4 * 1024 * 1024):
    (_, sig_tar), (control, ctl_tar), (data, data_tar) = segments(package, 3, data_limit)
    check_signature(sig_tar, control, tmp, label)
    with tarfile.open(fileobj=io.BytesIO(ctl_tar), mode="r:") as ctl:
        members = ctl.getmembers()
        require(all(m.isfile() for m in members) and len({m.name for m in members}) == len(members),
                "duplicate or non-file in signed package control")
        lines = ctl.extractfile(".PKGINFO").read().decode().splitlines()
        hooks = {m.name: sha256(ctl.extractfile(m).read()) for m in members if m.name != ".PKGINFO"}
    meta = {}
    for key in ["pkgname", "pkgver", "arch", "license", "origin", "commit", "datahash"]:
        prefix = key + " = "
        meta[key], = [line[len(prefix):] for line in lines if line.startswith(prefix)]
    require(sha256(data) == meta["datahash"], "compressed data digest mismatch")
    altered_data = bytes([data[0] ^ 1]) + data[1:]
    require(sha256(altered_data) != meta["datahash"], "altered data digest matched")
    identity = "Q1" + base64.b64encode(hashlib.sha1(control).digest()).decode()
    return meta, identity, data_tar, hooks, lines


def check_package(path, digest, names, root, database, index, tmp):
    package = pinned(path, digest, 1024 * 1024)
    meta, identity, data_tar, _, _ = signed_package(package, path.name, tmp)
    record, = [block.splitlines() for block in database.split("\n\n")
               if "P:" + meta["pkgname"] in block.splitlines()]
    require("C:" + identity in record, "installed APK identity mismatch")
    for field, label in [("pkgver", "V:"), ("origin", "o:"), ("license", "L:"), ("commit", "c:")]:
        require(label + meta[field] in record, f"installed field mismatch: {field}")
    installed_arch, = [line[2:] for line in record if line.startswith("A:")]
    require((meta["arch"], installed_arch) ==
            (("noarch" if meta["pkgname"] == "busybox-binsh" else "aarch64"), "aarch64"),
            "unexpected architecture pair")
    index_row, = [block.splitlines() for block in index.split("\n\n")
                  if "P:" + meta["pkgname"] in block.splitlines()]
    for expected in ["C:" + identity, "V:" + meta["pkgver"], "c:" + meta["commit"], "A:" + installed_arch]:
        require(expected in index_row, f"package index mismatch: {expected}")
    matched = {}
    with tarfile.open(fileobj=io.BytesIO(data_tar), mode="r:") as payload:
        for name in names:
            matched[name] = tar_field(payload, name)
            require(matched[name] == tar_field(root, "./" + name), f"rootfs differs: {name}")
    return {"apk_sha256": digest, "control_identity": identity, "signed_metadata": meta,
            "installed_and_index_arch": installed_arch, "matched_rootfs_entries": matched}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("minirootfs", type=Path)
    parser.add_argument("apk_directory", type=Path)
    parser.add_argument("release_index", type=Path)
    parser.add_argument("--remaining-apks", type=Path, help="Also compare the other 13 installed packages")
    args = parser.parse_args()
    raw = pinned(args.minirootfs, ROOTFS, 5 * 1024 * 1024)
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as root, tempfile.TemporaryDirectory() as tmp:
        key = root.extractfile("./etc/apk/keys/" + KEY).read()
        require(sha256(key) == KEY_SHA256, "unexpected rootfs package key")
        tmp = Path(tmp)
        (tmp / "release.pub").write_bytes(key)
        database = root.extractfile("./lib/apk/db/installed").read().decode()
        index = check_index(args.release_index, tmp)
        if args.remaining_apks is not None:
            from installed_payloads import inventory

            review = inventory(root, database, index, args.apk_directory, args.remaining_apks,
                               PACKAGES, signed_package, tmp)
            print(json.dumps({"scope": "fixed signed APK payloads and release rootfs",
                              "rootfs_sha256": ROOTFS, "release_index_sha256": INDEX_SHA256,
                              "apk_key_sha256": KEY_SHA256, "inventory": review}, indent=2))
            return
        rows = {name: check_package(args.apk_directory / name, digest, members, root, database, index, tmp)
                for name, (digest, members) in PACKAGES.items()}
    print(json.dumps({"rootfs_sha256": ROOTFS, "apk_key_sha256": KEY_SHA256, "packages": rows,
                      "signature": "RSA PKCS#1 v1.5 / SHA-1 on each compressed control stream",
                      "release_index": "signature verified, altered index rejected, three installed records matched",
                      "negative_cases_per_apk": ["one altered control byte rejected by OpenSSL",
                                                 "one altered data byte rejected by signed SHA-256"]},
                     indent=2))


if __name__ == "__main__":
    main()
