"""宿主核对私有管道 0.1。只接受本次请求和已登记的程序，不解析终端文本。"""
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import secrets
import stat

from agent_review_transport import TableError


ROOT = Path(__file__).resolve().parents[1]
PROFILE = ROOT / "contracts/agent-review-handoff/v0.1/profile.json"
PROFILE_ID = "sha256:c03748ca5ec14c0ccb286f736dc4808931dac1b91f4092f6892d68ab79cd7dc9"
# 按辅助示例源码清单在验收时独立重建，不能采用对端自报的摘要。
GENERATOR = "sha256:24f4d8b7e45fbd85ecec287f308e53d75cc4aad3a6c416e5844d922b9a60ba23"
# 从原程序的规范 IR 登记输入表和行类型，独立重建期望的输入世界。
INPUT_TYPES = {
    "events": ("sha256:4f647174d47a5a0339af32814099f6ecc5489bc50b19fdd80c1170f506314aa3",
               "sha256:da2d50ef926f68d80f305635e5e91cb231b13afc4df36094ef9ce898ba5b4863"),
    "summary": ("sha256:7d2114555e416ba3a3710baaa5d3f1406724ca27ae05c3ab0f9701d1d81de464",
                "sha256:0cd22541368f366cc85a776e0595090c0a6c45a1cc1f6bbe69c2ca4edbe76439"),
}
DIGEST = re.compile(r"sha256:[0-9a-f]{64}")
DECIMAL = re.compile(r"0|[1-9][0-9]{0,7}")
REPLAY_STAGES = ("Binding", "World", "Input", "Pre", "Evaluation", "Output", "Diagnosis")
WRONG_TARGET = "成功诊断或保证目标不符"
DETAILS = {
    "source": {"read": "源码读取失败", "size": "源码超过 64 KiB", "encoding": "源码编码无效",
               "compile": "源码翻译失败"},
    "binding": {"identity": "程序身份不符", "schema": "表声明不符", "mapping": "字段来源不符",
                "rows": "行输入不符", "world": "输入世界不符", "target": WRONG_TARGET},
    "replay": {"input": "输入拒绝", "pre": "前提拒绝，未执行转换",
               "noncanonical": "输入世界不规范", "internal": "重放内部错误"},
    "limit": {"rows": "行输入或输出超限", "replay": "资源超限"},
    "violated": {"false": "本次输入违反保证", "program-fault": "本次输入违反保证"},
}


def digest(raw):
    return "sha256:" + sha256(raw).hexdigest()


def prefix(raw):
    return len(raw).to_bytes(4, "big") + raw


def encode(obj):
    return json.dumps(obj, separators=(",", ":"), sort_keys=True).encode("ascii")


def context(call, raw, source, projection):
    parts = (call, digest(raw[0]), digest(raw[1]), source["task"], source["window"],
             source["actor"], source["scope"], digest(projection))
    return digest(b"radishaxiom-agent-review-context-v0.1\0"
                  + b"".join(prefix(p.encode("ascii")) for p in parts))


def world(rows, shape):
    port = shape["port"]
    table, record = INPUT_TYPES[port]
    fields = shape["fields"]
    values = []
    for row in rows[port]:
        items = [{"name": key, "value": {"kind": "text" if fields[key] == "Text" else "int",
                                         "value": row[key]}} for key in sorted(fields)]
        values.append({"kind": "record", "record_type": record, "fields": items})
    return digest(encode([{"interface": port, "table_type": table, "rows": values}]))


def matches(obj, keys):
    return isinstance(obj, dict) and obj.keys() == set(keys)


def bounded(value, depth=1):
    if isinstance(value, str):
        return True
    if depth > 8:
        return False
    if isinstance(value, dict) and len(value) <= 32:
        return all(bounded(v, depth + 1) for v in value.values())
    if isinstance(value, list) and len(value) <= 100:
        return all(bounded(v, depth + 1) for v in value)
    return False


def decode(packet, stage):
    # 不允许转义或非 ASCII 别名。重编码逐字比较同时排除重复键、键序变化和空白。
    if (len(packet) <= 65536 and len(packet) >= 6 and int.from_bytes(packet[:4], "big") == len(packet) - 4
            and packet[4:].isascii() and b"\\" not in packet[4:]):
        try:
            obj = json.loads(packet[4:].decode("ascii"))
        except (ValueError, RecursionError):
            raise TableError(stage, "交接帧编码不符") from None
        if isinstance(obj, dict) and bounded(obj) and encode(obj) == packet[4:]:
            return obj
    raise TableError(stage, "交接帧编码不符")


def read_file(path, stage, label):
    def opener(name, flags):
        return os.open(name, flags | os.O_NOFOLLOW | os.O_NONBLOCK)

    try:
        if not stat.S_ISREG(path.lstat().st_mode):
            raise TableError(stage, label + "需要普通文件")
        with open(path, "rb", opener=opener) as f:
            if not stat.S_ISREG(os.fstat(f.fileno()).st_mode):
                raise TableError(stage, label + "需要普通文件")
            raw = f.read(65537)
    except OSError:
        raise TableError(stage, label + "读取失败") from None
    if len(raw) > 65536:
        raise TableError(stage, label + "超过 64 KiB")
    return raw


def load_profile():
    raw = read_file(PROFILE, "tally", "交接登记")
    if digest(raw) != PROFILE_ID:
        raise TableError("tally", "交接登记不符")
    return json.loads(raw)


class Session:
    """一次调用只持有一条帧序列。宿主独立核算行值后才能继续。"""

    def __init__(self, source, raw, projection):
        self.profile = load_profile()
        self.limits = digest(encode(self.profile["limits"]))
        self.maximum = {k: int(v) for k, v in self.profile["limits"].items() if k != "ir_json"}
        try:
            call = secrets.token_hex(16)
        except OSError:
            raise TableError("tally", "调用标识生成失败") from None
        self.common = dict(call=call, context=context(call, raw, source, projection),
                           previous="start", version=self.profile["version"])
        self.stage = "tally"
        self.bound = None

    def check(self, ok, reason="交接帧与本次请求不符"):
        if not ok:
            raise TableError(self.stage, reason)

    def exchange(self, pipe, step, expected, **body):
        packet = prefix(encode(dict(self.common, step=step, **body)))
        pipe.send(packet, last=step == "Go")
        self.common["previous"] = digest(packet)
        reply = pipe.receive()
        msg = decode(reply, self.stage)
        kind = msg.get("step")
        self.check(kind in (expected, "Error"))
        self.check(matches(msg, self.profile["common"] + self.profile["steps"][kind]))
        self.check(all(msg[k] == v for k, v in self.common.items()))
        self.common["previous"] = digest(reply)
        if kind == "Error":
            error = self.failure(msg, expected)
            self.check(pipe.finish() == error.code, "错误帧与退出状态不符")
            raise error
        rows = msg["rows"]
        self.check(msg["rows_digest"] == digest(encode(rows)), "表内容摘要不符")
        return msg

    def binding(self, item):
        profile = self.profile
        stage = self.stage
        expected = profile["stages"][stage]
        shape = profile["shapes"][stage]
        self.check(matches(item, profile["binding"]))
        self.check(item["stage"] == stage and item["approved"] == expected["target"]
                   and item["generator"] == GENERATOR and item["limits"] == self.limits
                   and item["input"] == shape["input"] and item["output"] == shape["output"]
                   and item["rows_digest"] == digest(encode(self.inputs))
                   and item["world"] == world(self.inputs, shape["input"]), "交接身份、形状或输入不符")
        actual = item["actual"]
        self.check(matches(actual, expected) and actual["profile"] == expected["profile"]
                   and actual["source"] == self.source_id
                   and all(isinstance(actual[k], str) and DIGEST.fullmatch(actual[k])
                           for k in expected if k != "profile"), "程序身份不符")
        if item["purpose"] == "deliver":
            self.check(actual == dict(expected, source=self.source_id), WRONG_TARGET)
        else:
            self.check(item["purpose"] == "diagnose"
                       and all(actual[k] != expected[k] for k in ("source", "ir", "p2", "target")),
                       "诊断身份不符")

    def usage(self, obj):
        self.check(matches(obj, self.maximum)
                   and all(isinstance(v, str) and DECIMAL.fullmatch(v) and int(v) <= self.maximum[k]
                           for k, v in obj.items()), "资源用量不符")
        return {k: int(v) for k, v in obj.items()}

    def cumulative(self, before, after, bound=None):
        low, high = self.usage(before), self.usage(after)
        self.check(all(low[k] <= high[k] for k in low), "累计用量倒退")
        if bound is not None:
            self.check(high["output_bytes"] - low["output_bytes"] == len(encode(bound))
                       and high["rows"] - low["rows"] == len(bound["summary"]), "绑定用量不符")

    def record(self, obj, outcome):
        self.check(matches(obj, self.profile["record"]) and obj["outcome"] == outcome
                   and isinstance(obj["observation"], str) and DIGEST.fullmatch(obj["observation"]),
                   "重放观察不符")
        self.cumulative(obj["usage"], obj["total"])

    def summary(self, pipe, projection, source_id):
        self.inputs = json.loads(projection)
        self.source_id = source_id
        msg = self.exchange(pipe, "Open", "Summary", source=source_id, rows=self.inputs,
                            rows_digest=digest(projection), generator=GENERATOR, limits=self.limits)
        self.binding(msg["binding"])
        self.check(msg["binding"]["purpose"] == "deliver", WRONG_TARGET)
        self.record(msg["record"], "TargetNotViolated")
        self.intermediate = msg["record"]["total"]
        return msg

    def prepare(self, pipe, expected, source_id):
        self.stage = "select"
        self.source_id = source_id
        msg = self.exchange(pipe, "Prepare", "Bound", source=source_id)
        self.check(msg["mapping"] == self.profile["mapping"], "字段来源或策略不符")
        self.check(msg["rows"] == expected, "汇总明细或策略参数交接不符")
        self.inputs = msg["rows"]
        self.binding(msg["binding"])
        self.cumulative(self.intermediate, msg["first_total"], self.inputs)
        self.bound = msg["binding"]

    def result(self, pipe):
        purpose = self.bound["purpose"]
        msg = self.exchange(pipe, "Go", "Result", purpose=purpose)
        self.check(purpose == "deliver" and msg["binding"] == self.bound, WRONG_TARGET)
        self.record(msg["record"], "TargetNotViolated")
        return msg

    def failure(self, msg, expected):
        at, reason, detail = msg["at"], msg["reason"], msg["detail"]
        position = {"Summary": ("open", "tally"), "Bound": ("prepare", "bind"), "Result": ("go", "select")}
        self.check(at in position[expected] and isinstance(reason, str) and reason in DETAILS
                   and isinstance(detail, str) and detail in DETAILS[reason], "错误帧类别不符")
        label = DETAILS[reason][detail]
        resource, trace = msg["resource"], msg["trace"]
        if (reason, detail) == ("limit", "replay"):
            self.check(matches(resource, ("stage", "dimension")) and resource["stage"] in REPLAY_STAGES
                       and isinstance(resource["dimension"], str) and resource["dimension"] in self.maximum)
            dimension = "".join(p.title() for p in resource["dimension"].split("_"))
            label += f"（{resource['stage']} / {dimension}）"
        else:
            self.check(resource == {})

        if trace == {}:
            # 源码在 Open / Prepare 后各读一次。进入 select 必须已经具备 Bound。
            allowed = {
                "open": {"source": ("read", "size", "encoding"), "binding": ("identity", "rows")},
                "tally": {"source": ("compile",), "binding": ("identity", "rows"), "limit": ("rows", "replay")},
                "prepare": {"source": ("read", "size", "encoding", "compile"), "binding": ("identity",)},
                "bind": {"binding": ("schema", "rows", "mapping", "world"), "limit": ("rows", "replay")},
                "go": {"binding": ("identity",)},
            }
            self.check(detail in allowed.get(at, {}).get(reason, ()))
        else:
            self.check(at == self.stage and (matches(trace, ("binding",)) or matches(trace, ("binding", "record"))))
            binding = trace["binding"]
            if at == "select":
                self.check(binding == self.bound)
            else:
                self.binding(binding)
            if reason == "violated":
                outcome = "TargetViolated"
            elif reason == "binding":
                self.check(detail == "target" and binding["purpose"] == "diagnose")
                outcome = "TargetNotViolated"
            elif reason == "replay" and detail in ("input", "pre"):
                outcome = "InputRejected" if detail == "input" else "PreRejected"
            else:
                self.check(reason in ("limit", "replay"))
                if "record" not in trace:
                    self.check(detail != "rows" and resource.get("stage") != "Diagnosis")
                    return TableError(self.stage, label)
                self.check(reason == "limit" and (detail == "rows" or resource["stage"] == "Diagnosis"))
                outcome = "TargetNotViolated"
            self.record(trace.get("record"), outcome)
        return TableError(self.stage, label, 1 if reason == "violated" else 2)
