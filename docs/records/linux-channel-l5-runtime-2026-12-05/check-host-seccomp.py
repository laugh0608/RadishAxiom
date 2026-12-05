"""Replay the dated L4 syscall and collector review without executing the image."""
import argparse
import csv
import hashlib
import io
import json
import re
import runpy
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
PROFILE = "536529b665dd0972c37bfb569f5d4ac8a53592e7b00752bc39ff063ca9864c74"
SYSCALLS = "3fc607fffc9c3b0aca77fd6ffc3aa0f86c61b90dc255baedfc396e9a5e102fdc"
L4_RECEIPT = "dc450f5f269cc653a3af91cf2afc7d576afd508c4e69dfe74cbb293940165059"
CALLS = ("clone", "pidfd_open", "execveat", "close_range", "rt_sigtimedwait",
         "ppoll", "pidfd_send_signal", "waitid")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def checked_bytes(path, digest):
    data = path.read_bytes()
    require(hashlib.sha256(data).hexdigest() == digest, f"digest mismatch: {path}")
    return data


def delivery_sources(directory):
    receipt = json.loads(checked_bytes(directory / "records/l4-acceptance.json", L4_RECEIPT))
    artifact = receipt["artifact"]
    elf = checked_bytes(directory / artifact["path"], artifact["digest"].removeprefix("sha256:"))
    inputs, = (f for f in receipt["files"] if f["path"] == "records/inputs.json")
    manifest = json.loads(checked_bytes(directory / inputs["path"], inputs["digest"].removeprefix("sha256:")))
    sources = {s["path"]: s["digest"].removeprefix("sha256:") for s in manifest["sources"]}
    collector = manifest["collector"]
    retained, = (f for f in receipt["files"] if f["path"] == "records/collector.sh")
    body = checked_bytes(directory / retained["path"], retained["digest"].removeprefix("sha256:"))
    require(retained["digest"] == collector["digest"] and
            len(body) == retained["bytes"] == collector["bytes"], "collector input binding")
    require(elf.count(body) == 1, "collector binding")
    for source in ("channel_init", "channel_io", "syscall", "syscall_channel"):
        path = f"crates/solver-bootstrap-linux/src/{source}.rs"
        checked_bytes(ROOT / path, sources[path])
    constants = {}
    for crate in ("solver-bootstrap-linux", "solver-supervision-core"):
        path = f"crates/{crate}/src/abi.rs"
        text = checked_bytes(ROOT / path, sources[path]).decode()
        for name, value in re.findall(r"const (\w+): (?:i32|u64) = (\d+);", text):
            constants[name] = int(value)
    return constants, body


def review_calls(profile, rows, constants):
    name_column = rows.fieldnames[0]
    require(name_column.startswith("#syscall "), "unexpected syscall table header")
    numbers = {row[name_column]: row["aarch64"] for row in rows}
    require(profile["defaultAction"] == "SCMP_ACT_ERRNO", "unexpected profile default")
    result = {}
    for name in CALLS:
        number = constants["NR_CHANNEL_CLONE" if name == "clone" else "NR_" + name.upper()]
        require(int(numbers[name]) == number, f"AArch64 number: {name}")
        candidates = [rule for rule in profile["syscalls"] if name in rule["names"]]
        if name == "clone":
            # Fixed arm64, empty capability bounding set. Inspect only this call.
            rule, = (r for r in candidates if r.get("excludes") == {
                "caps": ["CAP_SYS_ADMIN"], "arches": ["s390", "s390x"]})
            arg, = rule["args"]
            require("includes" not in rule and arg["op"] == "SCMP_CMP_MASKED_EQ"
                    and arg["index"] == 0, "clone argument rule")
            flags = constants["SIGCHLD"]
            require(flags == 17 and (flags & arg["value"]) == arg.get("valueTwo", 0), "clone flags")
            match = {"argument": 0, "flags": flags, "mask": arg["value"], "expected": arg.get("valueTwo", 0)}
        else:
            rule, = candidates
            require(set(rule) == {"names", "action"}, f"condition on {name}")
            match = {}
        require(rule["action"] == "SCMP_ACT_ALLOW", f"profile action: {name}")
        result[name] = {"aarch64_nr": number, "upstream_action": rule["action"], **match}
    return result


def review_collector(body):
    harness = runpy.run_path(str(ROOT / "scripts/test-linux-channel.py"))
    awk = harness["collector_awk"](body.decode())
    raw = b"Uid:\t65532\t65532\t65532\t65532\nGid:\t65532\t65532\t65532\t65532\nGroups:\t\nNoNewPrivs:\t1\n"
    raw += b"".join(k + b":\t0000000000000000\n" for k in (b"CapInh", b"CapPrm", b"CapEff", b"CapBnd", b"CapAmb"))
    cases = {"omitted": raw, "disabled": raw + b"Seccomp:\t0\nSeccomp_filters:\t0\n",
             "filter": raw + b"Seccomp:\t2\nSeccomp_filters:\t1\n",
             "no_new_privs_zero": raw.replace(b"NoNewPrivs:\t1", b"NoNewPrivs:\t0")}
    outputs = {}
    for case, data in cases.items():
        r = harness["filt"]("status", data, awk=awk)
        expected = (125, b"") if case == "no_new_privs_zero" else (0, b"AXHC01\tstatus\tidentity-checked\n")
        require((r.returncode, r.stdout) == expected, f"status observation: {case}")
        outputs[case] = {"exit": r.returncode, "stdout": r.stdout.decode()}
    return outputs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", type=Path)
    parser.add_argument("syscalls_csv", type=Path)
    parser.add_argument("delivery", type=Path)
    args = parser.parse_args()
    profile = json.loads(checked_bytes(args.profile, PROFILE))
    rows = csv.DictReader(io.StringIO(checked_bytes(args.syscalls_csv, SYSCALLS).decode()))
    constants, body = delivery_sources(args.delivery)
    calls = review_calls(profile, rows, constants)
    print(json.dumps({"calls": calls, "collector": review_collector(body)}, indent=2))


if __name__ == "__main__":
    main()
