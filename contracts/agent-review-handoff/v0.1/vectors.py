"""只构造私有管道 0.1 的离线字节向量，不与应用或重放器通信。"""
from hashlib import sha256
import json
from pathlib import Path


HERE = Path(__file__).resolve().parent
REVIEW = HERE.parents[2] / "crates/axiom-ir/examples/rax/review"
PROFILE = json.loads((HERE / "profile.json").read_bytes())


def digest(raw):
    return "sha256:" + sha256(raw).hexdigest()


def encode(obj):
    return json.dumps(obj, separators=(",", ":"), sort_keys=True).encode("ascii")


def prefix(raw):
    return len(raw).to_bytes(4, "big") + raw


def vectors():
    call = "00112233445566778899aabbccddeeff"
    generator = digest(b"radishaxiom-agent-review-generator-v0.1\0"
                       + prefix(b"fixture/main.rs") + prefix(b"fn main() {}\n"))
    limits = digest(encode(PROFILE["limits"]))
    events = {"events": [
        {"bucket": key, "eid": f"E{i:02d}", "ordinary": str(int(i not in (2, 5, 8)))}
        for i, key in enumerate("JJJJKKKK", 1)
    ]}
    summary = {"summary": [{"bucket": "J", "calls": "4", "normal": "3"},
                           {"bucket": "K", "calls": "4", "normal": "2"}]}
    bound = {"summary": [dict(row, first="1", minimum="2") for row in summary["summary"]]}
    review = {"review": [{"bucket": "J", "protected_count": "1", "revisit": "2"},
                         {"bucket": "K", "protected_count": "2", "revisit": "1"}]}
    source = (REVIEW / "second/source.json").read_bytes()
    received = (REVIEW / "second/events.json").read_bytes()
    fields = (call, digest(source), digest(received), "T02", "W02", "U01", "S01", digest(encode(events)))
    context = digest(b"radishaxiom-agent-review-context-v0.1\0"
                     + b"".join(prefix(s.encode("ascii")) for s in fields))

    # 以下世界、观察与用量专测编码，不冒充一次真实的重放。
    def usage(output):
        return {k: str(output) if k == "output_bytes" else "1"
                for k in PROFILE["limits"] if k != "ir_json"}

    def binding(stage, rows):
        actual = PROFILE["stages"][stage]
        assert digest((REVIEW / f"{stage}.rax").read_bytes()) == actual["source"]
        item = dict(actual=actual, approved=actual["target"], generator=generator,
                    limits=limits, stage=stage, purpose="deliver", rows_digest=digest(encode(rows)),
                    world=digest(("fixture-world-" + stage).encode()), **PROFILE["shapes"][stage])
        assert sorted(item) == PROFILE["binding"]
        return item

    def record(stage):
        item = dict(observation=digest(("fixture-observation-" + stage).encode()),
                    outcome="TargetNotViolated", usage=usage(1500), total=usage(1800))
        assert sorted(item) == PROFILE["record"]
        return item

    def frame(previous, step, **body):
        if "rows" in body:
            body["rows_digest"] = digest(encode(body["rows"]))
        assert sorted(body) == PROFILE["steps"][step]
        common = dict(version=PROFILE["version"], call=call, context=context, previous=previous, step=step)
        assert sorted(common) == PROFILE["common"]
        return prefix(encode({**common, **body}))

    stages = PROFILE["stages"]
    opened = frame("start", "Open", generator=generator, limits=limits,
                   source=stages["tally"]["source"], rows=events)
    counted = frame(digest(opened), "Summary", binding=binding("tally", events),
                    record=record("tally"), rows=summary)
    prepare = frame(digest(counted), "Prepare", source=stages["select"]["source"])
    second = binding("select", bound)
    ready = frame(digest(prepare), "Bound", binding=second, first_total=usage(2000),
                  mapping=PROFILE["mapping"], rows=bound)
    go = frame(digest(ready), "Go", purpose="deliver")
    result = frame(digest(go), "Result", binding=second, record=record("select"), rows=review)
    error = frame(digest(prepare), "Error", at="prepare", detail="read",
                  reason="source", resource={}, trace={})
    assert max(len(opened), len(counted), len(prepare) + len(go),
               len(ready) + len(result), len(error)) <= 65536
    return opened, counted, prepare, ready, go, result, error


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("请启用断言")
    packets = vectors()
    names = ("Open", "Summary", "Prepare", "Bound", "Go", "Result", "Error")
    for name, packet in zip(names, packets, strict=True):
        print(name, len(packet), digest(packet))
    assert digest(b"".join(packets)) == "sha256:123274e72ffc4cd5bfe2419ece224bfb423b7ee130ced7058e942f0083eaf1f5"
