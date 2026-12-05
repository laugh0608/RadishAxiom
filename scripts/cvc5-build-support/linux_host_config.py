"""Fixed L5 create profile and pre-start inspect checks for the retained L4."""
import csv
from dataclasses import dataclass
import io
from pathlib import Path
import re


INDEX = "sha256:fd791d74b68913cbb027c6546007b3f0d3bc45125f797758156952bc2d6daf40"
MANIFEST = "sha256:d858bb5442632a31bd4bca6c5e601dbe6b536fd7942092ea6a08a0a95805693c"
ELF = "a888541af00efe30f85ef4222f2914266d864d156045fc28dde90b45caaccbcc"
RUNTIME = str(Path(__file__).resolve().parents[2] / ".tmp/linux-channel-delivery" / ELF / "runtime")
ENTRY = "/mnt/axiom-linux-channel-init"
ENV = ("PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", "LANG=C", "LC_ALL=C", "TZ=UTC")
# In a clean CLI environment a bare key is an unset directive in Engine, not an assignment.
ENV_DIRECTIVES = (*ENV, "HOSTNAME")
MOUNTS = (
    ("/proc/sys/kernel/random/boot_id", "/host-observe/boot-id", "disabled"),
    ("/proc/filesystems", "/host-observe/filesystems", "disabled"),
    ("/proc/1/mountinfo", "/host-observe/init-mountinfo", "disabled"),
    ("/sys/fs/cgroup", "/host-observe/cgroup", "readonly"),
    (RUNTIME, "/mnt", "disabled"),
)
MASKED = {"/proc/acpi", "/proc/asound", "/proc/interrupts", "/proc/kcore", "/proc/keys",
          "/proc/latency_stats", "/proc/sched_debug", "/proc/scsi", "/proc/timer_list",
          "/proc/timer_stats", "/sys/devices/virtual/powercap", "/sys/firmware"}
READONLY = {"/proc/bus", "/proc/fs", "/proc/irq", "/proc/sys", "/proc/sysrq-trigger"}


@dataclass(frozen=True)
class Batch:
    run_id: str
    daemon = "ad69e9f6-8215-4c61-96df-1178e1368456"
    image = INDEX
    label_key = "org.radishaxiom.l5.run-id"

    def __post_init__(self):
        if not isinstance(self.run_id, str) or not re.fullmatch("[0-9a-f]{64}", self.run_id):
            raise ValueError("invalid-run-id")

    @property
    def name(self):
        return "axiom-l5-" + self.run_id

    @property
    def report_binding(self):
        return dict(run_id=self.run_id,
                    input_binding="sha256:f11fddf09e22685bcca4ba7fda0cdf24a4e094699d82cd11d263cd1ff3097ecc",
                    collector_digest="sha256:e1f884bc7762c5cd64a456b93785860810cd16ba21bb1a67a9bb5607a71f54ae")

    @property
    def create_args(self):
        args = ["create", "--pull=never", "--platform=linux/arm64/v8", "--name", self.name,
                "--label", self.label_key + "=" + self.run_id, "--user=65532:65532", "--workdir=/",
                "--read-only", "--cap-drop=ALL", "--security-opt=no-new-privileges=true",
                "--runtime=runc", "--network=none", "--ipc=none", "--cgroupns=host", "--init=false",
                "--no-healthcheck", "--restart=no", "--log-driver=none", "--memory=128m",
                "--memory-swap=128m", "--cpus=0.5", "--pids-limit=16", "--ulimit=nofile=64:64"]
        for value in ENV_DIRECTIVES:
            args.extend(("--env", value))
        for source, target, recursive in MOUNTS:
            spec = io.StringIO()
            csv.writer(spec).writerow(("type=bind", "source=" + source, "target=" + target, "readonly",
                                       "bind-propagation=rprivate", "bind-recursive=" + recursive))
            args.extend(("--mount", spec.getvalue().removesuffix("\r\n")))
        return (*args, "--entrypoint=" + ENTRY, INDEX, "--run-id", self.run_id)


def require(condition, field):
    if not condition:
        raise ValueError("created-config:" + field)


def matches(value, expected):
    # Compare JSON types even inside options or limits (False is not the integer zero).
    if type(value) is not type(expected):
        return False
    if isinstance(expected, dict):
        return value.keys() == expected.keys() and all(matches(value[k], v) for k, v in expected.items())
    if isinstance(expected, list):
        return len(value) == len(expected) and all(matches(a, b) for a, b in zip(value, expected))
    return value == expected


def fields(obj, expected, group):
    require(isinstance(obj, dict), group)
    for key, value in expected.items():
        require(key in obj, group + "." + key + ":missing")
        require(matches(obj[key], value), group + "." + key)


def string_set(value, group):
    require(isinstance(value, list) and all(isinstance(v, str) for v in value), group)
    result = set(value)
    require(len(result) == len(value), group)
    return result


def mounts_by_target(rows, key, group):
    require(isinstance(rows, list) and len(rows) == len(MOUNTS), group)
    result = {}
    for row in rows:
        require(isinstance(row, dict) and isinstance(row.get(key), str) and row[key] not in result, group)
        result[row[key]] = row
    require(result.keys() == {target for _, target, _ in MOUNTS}, group)
    return result


def check_created(item, batch):
    """Check the created container against the single retained image and delivery."""
    args = ["--run-id", batch.run_id]
    fields(item, {"Path": ENTRY, "Args": args, "Platform": "linux", "RestartCount": 0}, "container")
    descriptor = item.get("ImageManifestDescriptor")
    fields(descriptor, {"digest": MANIFEST, "size": 1025, "mediaType": "application/vnd.oci.image.manifest.v1+json"}, "manifest")
    fields(descriptor.get("platform"), {"os": "linux", "architecture": "arm64", "variant": "v8"}, "platform")

    config = item.get("Config")
    fields(config, {"Image": INDEX, "Entrypoint": [ENTRY], "Cmd": args, "User": "65532:65532", "WorkingDir": "/",
                    "Hostname": item["Id"][:12], "Domainname": "",
                    "Labels": {batch.label_key: batch.run_id}, "Healthcheck": {"Test": ["NONE"]},
                    "Tty": False, "OpenStdin": False, "StdinOnce": False, "AttachStdin": False,
                    "AttachStdout": True, "AttachStderr": True}, "Config")
    require(string_set(config.get("Env"), "Config.Env") == set(ENV_DIRECTIVES), "Config.Env")
    require("Volumes" in config and config["Volumes"] in (None, {}), "Config.Volumes")
    require(config.get("ExposedPorts") in (None, {}), "Config.ExposedPorts")
    for key in ("OnBuild", "Shell"):
        require(config.get(key) in (None, []), "Config." + key)

    host = item.get("HostConfig")
    fields(host, {"ReadonlyRootfs": True, "Privileged": False, "CapDrop": ["ALL"],
                  "SecurityOpt": ["no-new-privileges=true"], "Runtime": "runc", "NetworkMode": "none",
                  "IpcMode": "none", "PidMode": "", "UTSMode": "", "UsernsMode": "", "CgroupnsMode": "host",
                  "CgroupParent": "", "Init": False, "AutoRemove": False, "PublishAllPorts": False,
                  "RestartPolicy": {"Name": "no", "MaximumRetryCount": 0}, "LogConfig": {"Type": "none", "Config": {}},
                  "Memory": 134217728, "MemorySwap": 134217728, "NanoCpus": 500000000, "PidsLimit": 16,
                  "Ulimits": [{"Name": "nofile", "Soft": 64, "Hard": 64}], "CpuPeriod": 0, "CpuQuota": 0,
                  "MemoryReservation": 0, "OomKillDisable": False, "OomScoreAdj": 0,
                  "CpuShares": 0, "CpusetCpus": "", "CpusetMems": "", "CpuRealtimePeriod": 0,
                  "CpuRealtimeRuntime": 0, "Cgroup": "", "VolumeDriver": "", "ContainerIDFile": ""}, "HostConfig")
    for key in ("CapAdd", "GroupAdd", "Devices", "DeviceRequests", "DeviceCgroupRules", "Binds", "VolumesFrom",
                "Links", "ExtraHosts", "Dns", "DnsSearch", "DnsOptions"):
        require(key in host and host[key] in (None, []), "HostConfig." + key)
    require("PortBindings" in host and host["PortBindings"] in (None, {}), "HostConfig.PortBindings")
    for key in ("Tmpfs", "Sysctls", "StorageOpt", "Annotations"):
        require(host.get(key) in (None, {}), "HostConfig." + key)
    masked = string_set(host.get("MaskedPaths"), "HostConfig.MaskedPaths")
    require(MASKED <= masked and all(re.fullmatch(r"/sys/devices/system/cpu/cpu[0-9]+/thermal_throttle", path)
                                     for path in masked - MASKED), "HostConfig.MaskedPaths")
    require(string_set(host.get("ReadonlyPaths"), "HostConfig.ReadonlyPaths") == READONLY, "HostConfig.ReadonlyPaths")

    network = item.get("NetworkSettings")
    require(isinstance(network, dict) and "Ports" in network and network["Ports"] in (None, {}), "NetworkSettings.Ports")
    nets = network.get("Networks")
    require(isinstance(nets, dict) and nets.keys() <= {"none"} and all(isinstance(v, dict) for v in nets.values()),
            "NetworkSettings.Networks")

    requested = mounts_by_target(host.get("Mounts"), "Target", "HostConfig.Mounts")
    resolved = mounts_by_target(item.get("Mounts"), "Destination", "Mounts")
    for source, target, recursive in MOUNTS:
        option = "NonRecursive" if recursive == "disabled" else "ReadOnlyForceRecursive"
        spec = {"Type": "bind", "Source": source, "Target": target, "ReadOnly": True,
                "BindOptions": {"Propagation": "rprivate", option: True}}
        fields(requested[target], spec, "HostConfig.Mounts" + target)
        require(requested[target].keys() == spec.keys(), "HostConfig.Mounts" + target)
        point = {"Type": "bind", "Source": source, "Destination": target, "RW": False,
                 "Propagation": "rprivate", "Mode": ""}
        require(matches(resolved[target], point), "Mounts" + target)


def snapshot_sizes(item, phase):
    for key in ("SizeRw", "SizeRootFs"):
        if type(item.get(key)) is not int or not 0 <= item[key] < 2**63:
            raise ValueError(f"{phase}-size:{key}")
    if item["SizeRootFs"] == 0 or item["SizeRootFs"] < item["SizeRw"]:
        raise ValueError(f"{phase}-size:inconsistent")
    return item["SizeRw"], item["SizeRootFs"]
