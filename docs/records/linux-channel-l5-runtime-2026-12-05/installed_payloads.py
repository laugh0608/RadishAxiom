"""Offline comparison for the fixed Alpine 3.23.5 release; package hooks are read as data."""
import base64
import hashlib
import io
import re
import tarfile

DB_FIELDS = ("P", "V", "C", "A", "S", "o", "L", "c")
LOCAL_FILES = {"etc/apk/arch", "etc/apk/repositories", "etc/apk/world",
               "lib/apk/db/installed", "lib/apk/db/scripts.tar.gz", "lib/apk/db/triggers"}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def sha256(raw):
    return hashlib.sha256(raw).hexdigest()


def package_records(text):
    records = {}
    for block in text.strip().split("\n\n"):
        header = block.partition("\nF:")[0].splitlines()
        fields = {}
        for tag in DB_FIELDS:
            fields[tag], = [line[2:] for line in header if line.startswith(tag + ":")]
        name = fields["P"]
        require(name not in records, "duplicate package: " + name)
        records[name] = fields, block.splitlines()
    return records


def owned_files(lines):
    result = {}
    directory = filename = None
    for line in lines:
        tag, value = line[:2], line[2:]
        if tag == "F:":
            directory, filename = value, None
        elif tag == "R:":
            require(directory is not None and "/" not in value, "invalid installed file path")
            filename = "/".join(filter(None, (directory, value)))
            require(filename not in result, "duplicate installed file")
            result[filename] = None
        elif tag == "Z:":
            require(filename is not None and result[filename] is None, "duplicate or misplaced file digest")
            result[filename] = value
    return result


def file_value(tar, member):
    if member.isfile():
        return tar.extractfile(member).read()
    require(member.issym(), "unexpected package member type: " + member.name)
    return member.linkname.encode()


def compare_members(payload, root, owners, pkgname):
    files = {}
    names = set()
    shadow = None
    omitted = []
    for m in payload:
        name = m.name
        require(name not in names and all(p not in ("", ".", "..") for p in name.split("/")),
                "duplicate or invalid payload path: " + name)
        names.add(name)
        if name in {"dev/pts", "dev/shm"}:
            require(m.isdir() and pkgname == "alpine-baselayout" and name not in root, "dev exclusion")
            omitted.append(name)
            continue
        target = root.get(name)
        require(target is not None, "missing rootfs member: " + name)
        image_member, image_value = target
        require((m.type, m.uid, m.mode) == (image_member.type, image_member.uid, image_member.mode),
                "rootfs type, owner or mode differs: " + name)
        if m.isdir():
            require(m.gid == image_member.gid, "directory group differs: " + name)
            continue
        value = file_value(payload, m)
        files[name] = "Q1" + base64.b64encode(hashlib.sha1(value).digest()).decode()
        if name == "etc/shadow":
            transformed, count = re.subn(rb"(?m)^root::", b"root:*:", value)
            require(m.isfile() and pkgname == "alpine-baselayout-data" and count == 1
                    and transformed == image_value and (m.gid, image_member.gid) == (0, 42),
                    "shadow differs from the release transformation")
            shadow = {"package_sha256": sha256(value), "rootfs_sha256": sha256(image_value),
                      "package_gid": m.gid, "rootfs_gid": image_member.gid}
        else:
            require(m.gid == image_member.gid and value == image_value,
                    "rootfs group, bytes or link target differs: " + name)
    require(files == owners, "installed file ownership or digest differs for " + pkgname)
    return names, files, omitted, shadow


def check_local_files(root, extra, hooks, trigger_lines, packages):
    applets = set(root["etc/busybox-paths.d/busybox"][1].decode().splitlines())
    require("bin/sh" in applets and "bin/sh" not in extra, "missing packaged shell alias")
    aliases = extra - LOCAL_FILES
    require(aliases == applets - {"bin/sh"}, "generated BusyBox path set differs")
    for name in aliases:
        m, link = root[name]
        require(m.issym() and link == b"/bin/busybox", "generated BusyBox link differs: " + name)
    require(LOCAL_FILES <= extra and all(root[n][0].isfile() for n in LOCAL_FILES), "APK state files differ")
    with tarfile.open(fileobj=io.BytesIO(root["lib/apk/db/scripts.tar.gz"][1]), mode="r:gz") as tar:
        observed = {}
        for m in tar:
            require(m.isfile() and m.name not in observed, "invalid stored package hook")
            observed[m.name] = sha256(tar.extractfile(m).read())
    require(observed == hooks, "stored hooks differ from signed controls")
    require(root["lib/apk/db/triggers"][1].decode().splitlines() == trigger_lines, "trigger data differs")
    world = root["etc/apk/world"][1].decode().splitlines()
    require(len(world) == len(set(world)) and set(world) <= packages, "invalid installed world")
    require(root["etc/apk/arch"][1] == b"aarch64\n", "rootfs architecture differs")
    repos = root["etc/apk/repositories"][1].decode().splitlines()
    require(repos == ["https://dl-cdn.alpinelinux.org/alpine/v3.23/" + section
                      for section in ("main", "community")], "release repository list differs")
    return {"busybox_links_outside_payload": len(aliases), "signed_hook_sha256": observed,
            "matched_trigger_registrations": len(trigger_lines), "world": world, "repositories": repos,
            "local_file_sha256": {n: sha256(root[n][1]) for n in sorted(LOCAL_FILES)}}


def inventory(root_tar, database, index_text, prior_dir, remaining_dir, prior_pins, signed_package, tmp):
    installed = package_records(database)
    index = package_records(index_text)
    require(len(installed) == 16, "unexpected installed set")
    root = {}
    for m in root_tar.getmembers():
        if m.name == ".":
            continue
        name = m.name.removeprefix("./")
        require(name != m.name and name not in root, "invalid or duplicate rootfs path")
        root[name] = m, None if m.isdir() else file_value(root_tar, m)
    payload_paths, all_owned, omitted = set(), set(), []
    hooks, triggers, packages = {}, [], {}
    shadow = None
    for name, (db, lines) in sorted(installed.items()):
        require(db == index[name][0], "signed index differs from installed metadata: " + name)
        filename = db["P"] + "-" + db["V"] + ".apk"
        require(re.fullmatch(r"[A-Za-z0-9_.+-]+\.apk", filename), "invalid APK filename")
        path = (prior_dir if filename in prior_pins else remaining_dir) / filename
        length = int(db["S"])
        require(0 < length <= 3 * 1024 * 1024, "signed package size out of range")
        with path.open("rb") as stream:
            raw = stream.read(length + 1)
        require(len(raw) == length, "file size differs from signed index: " + filename)
        digest = sha256(raw)
        if filename in prior_pins:
            require(digest == prior_pins[filename][0], "previous package digest differs")
        # The fixed libcrypto3 data tar alone exceeds the 4 MiB limit of the three-APK replay.
        limit = (5 if name == "libcrypto3" else 4) * 1024 * 1024
        meta, identity, data_tar, signed_hooks, control_lines = signed_package(raw, filename, tmp, limit)
        require(db["C"] == identity and db["A"] == "aarch64" and meta["arch"] in ("noarch", db["A"]),
                "package identity or architecture differs: " + filename)
        for key, tag in [("pkgname", "P"), ("pkgver", "V"), ("origin", "o"), ("commit", "c"), ("license", "L")]:
            require(meta[key] == db[tag], "package metadata differs: " + filename + " " + key)
        with tarfile.open(fileobj=io.BytesIO(data_tar), mode="r:") as payload:
            paths, files, excluded, changed = compare_members(payload, root, owned_files(lines), name)
        require(all_owned.isdisjoint(files), "file belongs to multiple signed payloads")
        all_owned.update(files)
        payload_paths.update(paths)
        omitted.extend(excluded)
        if changed:
            shadow = changed
        control_hex = base64.b64decode(identity[2:], validate=True).hex()
        for suffix, checksum in signed_hooks.items():
            hooks[name + "-" + db["V"] + ".X1" + control_hex + suffix] = checksum
        triggers.extend(identity + " " + l.removeprefix("triggers = ") for l in control_lines
                        if l.startswith("triggers = "))
        packages[name] = {"version": db["V"], "apk_sha256": digest, "control_identity": identity,
                          "data_sha256": meta["datahash"], "apk_arch": meta["arch"], "origin": db["o"],
                          "aports_commit": db["c"], "license": db["L"], "files_and_links": len(files)}
    require(sorted(omitted) == ["dev/pts", "dev/shm"] and shadow is not None, "release differences incomplete")
    extra = root.keys() - payload_paths
    generated = check_local_files(root, extra, hooks, triggers, set(packages))
    return {"packages": packages, "rootfs_paths": len(root), "unique_payload_paths": len(payload_paths),
            "signed_non_directory_entries": len(all_owned), "exact_payload_paths_in_rootfs": len(root) - len(extra) - 1,
            "excluded_payload_directories": sorted(omitted), "shadow_transformation": shadow,
            "outside_payload": generated}
