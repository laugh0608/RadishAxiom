---
maintenance: frozen
---

# 第三十九章附录 · 重放一次合成查错过程

2026-12-31 · [讨论与建议](39-application.md#question) · [输入的含义](39-application.md#input) · [验收边界](39-application.md#accept) · [讨论目录](README.md)

这是能复查设计取舍的实验记录。仅构造合成输入，在临时目录操作，未连接任何实际 Agent 日志或业务项目。两个 `.rax` 程序的结果是当前驱动的展示文本。本页把列名、排列、计数与组名范围固定下来，意外形状立即中止。没有规定生产机器接口。

<a id="how"></a>

## 从仓库根目录复跑

本机 macOS arm64，Python 3.14.5，ripgrep 16.0.0，Rust 1.97.1，起点 `eda2773`。使用已经存在的工具。以下命令只构建示例，从本页提取下方唯一的 Python 实验段，核对最后的完整输出。运行前可先阅读源码。

```sh
set -euo pipefail
cargo +1.97.1-aarch64-apple-darwin build -p radishaxiom-ir --example rax --locked --offline
python3 -B - <<'PY'
from pathlib import Path
import contextlib,io,re
p = Path('docs/records/language-design/39-replay.md')
src = p.read_text()
code, = re.findall(r'^\x60{3}python\n(.*?)\n^\x60{3}$', src, re.S | re.M)
out, = re.findall(r'^\x60{3}text\n(.*?)\n^\x60{3}$', src, re.S | re.M)
buf = io.StringIO()
with contextlib.redirect_stdout(buf):
    exec(compile(code,str(p),"exec"),{})
assert buf.getvalue()==out+"\n", (buf.getvalue(), out)
print("本页重放完成，输出逐字一致。",buf.getvalue().splitlines()[-1])
PY
```

<a id="programs"></a>

## 两份输入程序和独立对照

前两段三引号文本分别是第一段汇总和旧版筛选。`current` 应用本轮交接得到的三处修改。后续展示只筛选现有复盘结果，不改普通次数定义。所有源程序保持在临时目录。每个场景另建空的合成工作目录，`rg` 的搜索根仅限该目录。

一份输入有两个要分别核实的属性。它能否被这次转换接受，转换是否完整表达了原任务。故意改动组号、普通标记、输入行、中间表和参数的五个对照，需要回到原材料才能发现偏差。

```python
from pathlib import Path
import os, json, tempfile, re, subprocess, itertools
from collections import Counter
if not __debug__:
    raise RuntimeError("请关闭 Python 优化模式，重放需要执行全部断言。")
exe=(Path(os.environ.get("CARGO_TARGET_DIR","target"))/"debug/examples/rax").resolve()
assert exe.is_file()
tally="""type Flag = Int<0..=1>
type Count = Int<0..=100>
table Events key(eid) capacity(100) {
    eid: public Text, bucket: public Text, ordinary: public Flag
}
table Summary key(bucket) capacity(100) {
    bucket: public Text, calls: public Count, normal: public Count
}
transform tally(events: Events) -> summary: Summary effects []
ensures {
    forall e in events {
        match summary.lookup(e.bucket) {
            none => false,
            some(g) =>
                g.calls == events.count_where(t => t.bucket == e.bucket)
                and g.normal == events.sum_where(t => t.bucket == e.bucket, t => t.ordinary)
        }
    }
}
{
    return events.group(by: bucket, aggregates: {
        calls: count(), normal: sum(ordinary)
    })
}
"""
old="""type Count = Int<0..=100>
table Summary key(bucket) capacity(100) {
    bucket: public Text, calls: public Count, normal: public Count,
    first: public Count, minimum: public Count
}
table Review key(bucket) capacity(100) {
    bucket: public Text, revisit: public Count, protected_count: public Count
}
transform select_review(summary: Summary) -> review: Review effects []
requires {
    forall g in summary { g.first <= g.calls and g.normal <= g.calls }
}
ensures {
    forall g in summary {
        if g.minimum <= g.normal and g.normal == g.calls {
            match review.lookup(g.bucket) {
                none => false,
                some(r) => r.revisit == g.normal - g.first and r.protected_count == g.calls - g.normal
            }
        } else {
            review.must_miss(g.bucket)
        }
    }
}
{
    let picked = summary.filter(g => g.minimum <= g.normal and g.normal == g.calls)
    return picked.map(g => {
        g.bucket, revisit: g.normal - g.first, protected_count: 0
    })
}
"""
def trial(d,mode):
    # New synthetic tree per run. All edits and queries are known to this driver.
    d.mkdir()
    target=d/"unit07.txt"
    def edit(i,v):
        head=f"unit {i:02}"
        if i==7: head+=" route_07 "+("new_marker" if v else "old_marker")
        (d/f"unit{i:02}.txt").write_bytes((head+"\n").encode().ljust(4095,b".")+b"\n")
    for i in range(12): edit(i,0)
    requests=[
        ("G","route_07",1), ("R",0,1), ("G","route_07",1),
        ("R",0,1), ("R",0,0), ("R",64,1),
        ("R",64,0), ("G","route_07",1), ("G","new_marker",1),
        ("G","route_07",1), ("G","new_marker",1), ("R",0,0)]
    ledger,seen,answers,cache=[],{},[],{}
    stats=Counter()
    for j,(op,arg,normal) in enumerate(requests,1):
        if j==10: edit(7,1)
        rev=int(j>=10)
        identity=(rev,op,arg)
        bucket=seen.setdefault(identity,chr(65+len(seen)))
        key=(op,arg) if mode=="stale" else identity
        if normal and key in cache:
            answers.append(cache[key])
            continue
        if op=="G":
            proc=subprocess.run(["rg","--no-config","--json","--no-ignore","-j","1","-F",arg,"."],
                                capture_output=True,cwd=d,timeout=15)
            rows=[json.loads(t) for t in proc.stdout.splitlines()]
            info,=[row["data"]["stats"] for row in rows if row["type"]=="summary"]
            assert proc.returncode in (0,1) and not proc.stderr
            assert info["searches"]==12 and info["bytes_searched"]==49152
            hits=tuple((r["data"]["path"]["text"],r["data"]["line_number"],r["data"]["lines"]["text"])
                       for r in rows if r["type"]=="match")
            answer=(proc.returncode,hits)
            stats["searched"]+=info["bytes_searched"]
        else:
            with target.open("rb") as f:
                f.seek(arg)
                answer=f.read(64)
            assert len(answer)==64
            stats["read"]+=len(answer)
        answers.append(answer)
        stats[op]+=1
        stats["protected"]+=int(not normal)
        ledger.append(dict(eid=f"E{j:02}",bucket=bucket,ordinary=str(normal)))
        if normal and mode!="direct": cache[key]=answer
    print(mode,tuple(stats[k] for k in ("G","R","protected","searched","read")))
    return ledger,answers,stats

def check_rehearsal(d):
    raw,ref,a=trial(d/"direct","direct")
    grouped,alt,b=trial(d/"bounded","bounded")
    _,bad,c=trial(d/"stale","stale")
    assert ref==alt and len(ref)==12 and ref[8]==(1,()) and ref[10][0]==0
    assert [i for i,(x,y) in enumerate(zip(ref,bad),1) if x!=y]==[10,11]
    assert (a["G"],a["R"],b["G"],b["R"])==(6,6,4,5)
    assert a["protected"]==b["protected"]==c["protected"]==3
    assert [x['eid'] for x in grouped]==["E01","E02","E05","E06","E07","E09","E10","E11","E12"]
    print("retained",len(grouped),"changed answers ignoring version",10,11)
    return raw,grouped

counts=Counter()
def run(p,root,rows,expected=0):
    r=subprocess.run([exe,"run",p,"--rows","-"],input=json.dumps({root:rows}).encode(),
                     capture_output=True,timeout=10)
    diag=r.stderr.decode()
    assert "panicked" not in diag and r.returncode==expected,(p,r.returncode,diag[:350])
    counts[expected]+=1
    if expected:
        assert not r.stdout
        return diag
    assert "本次输入未违反保证" in diag
    return r.stdout.decode().splitlines()

def parse(lines,fields):
    out=[]
    regex=r'bucket="([A-Z][A-Z0-9]*)"  '+fields[0]+r'=([0-9]+)  '+fields[1]+r'=([0-9]+)'
    for line in lines:
        m=re.fullmatch(regex,line)
        assert m,line
        key,l,r=m.groups()
        out.append((key,int(l),int(r)))
    assert [x[0] for x in out]==sorted({x[0] for x in out})
    return out
def group(p,events):
    return parse(run(p,"events",events),("calls","normal"))
def bind(groups,n=2,first=1):
    return [dict(bucket=k,calls=str(c),normal=str(m),first=str(first),minimum=str(n)) for k,c,m in groups]
def review(p,groups,n=2,first=1):
    return parse(run(p,"summary",bind(groups,n,first)),("protected_count","revisit"))
def oracle(events):
    ids=[e["eid"] for e in events]
    assert ids==sorted(set(ids)) and len(ids)<=100
    keys=sorted({e["bucket"] for e in events})
    return [(k,len(q),q.count("1")) for k in keys
            for q in [[e["ordinary"] for e in events if e["bucket"]==k]]]
def desired(g,vers):
    return [(k,c-m,m-1) for k,c,m in g if m>1 and (vers!=0 or c==m)
            and (vers!=2 or m-1>=2)]
def write(d,name,code):
    p=d/(name+".rax")
    p.write_text(code)
    return p
current=old.replace("and g.normal == g.calls","and g.first <= g.normal").replace(
    "protected_count: 0","protected_count: g.calls - g.normal")
assert sum(a!=b for a,b in zip(old.splitlines(),current.splitlines()))==3

def main(d):
    events,after=check_rehearsal(d)
    t,o,v=[write(d,name,code) for name,code in [("tally",tally),("old",old),("current",current)]]
    docs=[]
    for p in (t,o,v):
        for task in ("check","ir","obligations"):
            r=subprocess.run([exe,task,p],capture_output=True,timeout=12,check=True)
            assert r.stdout
            if task=="ir": docs.append(r.stdout)
    assert len(set(docs))==3
    a=group(t,events)
    assert a==oracle(events)
    print("summary",a)
    before=review(o,a)
    now=review(v,a)
    tight=[r for r in now if r[2]>=2]
    print("V0 V1 V2",before,now,tight)
    assert (before,now,tight)==(desired(a,0),desired(a,1),desired(a,2))
    for sample in [after,[]]:
        b=group(t,sample)
        assert b==oracle(sample) and review(v,b)==[]
    print("main calls",sorted(counts.items()))
    # Stage-local tests. One batch may stand for many mutually exclusive summaries.
    combos=[(c,m) for c in range(1,101) for m in range(c+1)]
    assert len(combos)==5150
    totals=Counter()
    for start in range(0,len(combos),100):
        g=[(f"K{j:02}",c,m) for j,(c,m) in enumerate(combos[start:start+100])]
        v0=review(o,g)
        v1=review(v,g)
        v2=[r for r in v1 if r[2]>=2]
        assert (v0,v1,v2)==tuple(desired(g,i) for i in range(3))
        assert review(v,g,3)==v2
        assert all(reps+protected+1==dict((k,c) for k,c,m in g)[key]
                   for key,protected,reps in v1)
        totals.update({"V0":len(v0),"V1":len(v1),"V2":len(v2)})
    assert list(totals.values())==[99,4950,4851]
    print("pairs",len(combos),dict(totals))
    for size in (1,2,64,99,100):
        for i in (0,1,2):
            sample=[dict(eid=f"E{j:03}",bucket=("A" if i==0 else (f"K{j:03}" if i==1 else "AB"[j%2])),
                         ordinary=str(int(j%3!=0))) for j in range(size)]
            if size==100 and i==0:
                diag=run(t,"events",sample,2)
                assert "ResourceLimit" in diag and "ValueCells" in diag and "Output" in diag
                continue
            b=group(t,sample)
            assert b==oracle(sample)
            assert review(v,b)==desired(b,1)
    sample=[dict(eid=f"E{j:03}",bucket="A",ordinary="1") for j in range(101)]
    all_normal=run(t,"events",sample[:100],2)
    assert "Evaluation" in all_normal and "ValueCells" in all_normal
    print("100 in one group", "mixed refused at output, normal refused at evaluation")
    for invalid in [sample,[events[0],events[0]],[dict(events[0],ordinary="2")]]:
        assert run(t,"events",invalid,2)
    assert "前提拒绝" in run(v,"summary",bind([("A",1,2)]),2)
    # A correct downstream run does not establish that the input was faithfully relayed.
    cut=a[:1]+a[2:]
    assert review(v,cut)==[("A",0,2)] and cut!=oracle(events)
    wrong_group=[dict(r,bucket="A") if r["eid"]=="E10" else r for r in events]
    wrong_class=[dict(r,ordinary="1") if r["eid"]=="E05" else r for r in events]
    for broken in [wrong_group,wrong_class,events[1:]]:
        out=group(t,broken)
        assert out==oracle(broken) and out!=a and review(v,out)!=now
    tricky=[("J",4,3)]
    assert review(v,tricky)==[("J",1,2)]
    assert review(v,tricky,2,2)==[("J",1,1)]
    assert review(v,[("K",4,2)])==[("K",2,1)] and desired([("K",4,2)],2)==[]
    print("upstream mutations caught by original only",5)
    # Keep old obligation, change implementation alone, then reverse the mismatch.
    def blend(goals,impl):
        cut="\n{\n    let picked"
        return goals.split(cut)[0]+cut+impl.split(cut)[1]
    for j,code in enumerate([blend(old,current),blend(current,old),current.replace(
            "protected_count: g.calls - g.normal","protected_count: 0"),
            current.replace("revisit: g.normal - g.first","revisit: g.calls - g.first")]):
        badp=write(d,"bad"+str(j),code)
        assert "本次输入违反保证" in run(badp,"summary",bind([("B",3,2)]),1)
    print("four faulty implementations rejected")
    # Reject oversized, incomplete or unclassified evidence before producing a complete report.
    def screen(received,declared,complete):
        ids={k for k,flag in received}
        if not complete or len(ids)!=len(received) or len(ids)!=declared or declared>100:
            return "incomplete"
        if any(flag!="comparable" for k,flag in received):
            return "partial"
        return "ready"
    full=[(x["eid"],"comparable") for x in events]
    assert screen(full,12,True)=="ready"
    assert screen(full[:-1],12,True)==screen(full,12,False)=="incomplete"
    assert screen(full+[full[0]],13,True)=="incomplete"
    assert screen([],0,True)=="ready" and screen([],0,False)=="incomplete"
    assert screen(full+[("E13","no-version"),("E14","failed")],14,True)=="partial"
    print("coverage controls",7)
    print("all calls",sorted(counts.items()))

with tempfile.TemporaryDirectory() as tmp:
    main(Path(tmp))
```

<a id="results"></a>

## 运行输出

前三行依次列搜索次数、读片段次数、必做复核次数、`rg` 报告的搜索字节及读取片段返回的字节。三列版本列表中的元组依次为组名、必做复核数、普通重复数。`main calls` 已包含在 `all calls` 中。后者只统计最后这次驱动中的 `rax run`，不含静态命令、编写时单项探路和再次复跑。

```text
direct (6, 6, 3, 294912, 384)
bounded (4, 5, 3, 196608, 320)
stale (2, 5, 3, 98304, 320)
retained 9 changed answers ignoring version 10 11
summary [('A', 3, 3), ('B', 3, 2), ('C', 2, 1), ('D', 1, 1), ('E', 1, 1), ('F', 1, 1), ('G', 1, 0)]
V0 V1 V2 [('A', 0, 2)] [('A', 0, 2), ('B', 1, 1)] [('A', 0, 2)]
main calls [(0, 7)]
pairs 5150 {'V0': 99, 'V1': 4950, 'V2': 4851}
100 in one group mixed refused at output, normal refused at evaluation
upstream mutations caught by original only 5
four faulty implementations rejected
coverage controls 7
all calls [(0, 201), (1, 4), (2, 6)]
```

### 怎样解释失败

- 先前试写在输入字段比较中直接使用无目标范围的整数常量，原型拒绝，提示需要明确目标字段范围。最终例子用适配处附加的 `first` 和 `minimum`。在展示层增加筛选不需要改动这些原值。
- 表的 `capacity(100)` 与[驱动重放资源预算](../../../crates/axiom-ir/examples/rax/main.rs#L46)独立。先前试验预期所有合法形状都能跑完，实际发现一百条落在 A 一组的两个输入分别在输出与求值阶段耗尽 `ValueCells`。保留原输入、明确要求本次重现拒绝，未解除限制。正式产品若希望支持这些输入，还欠能力和预算验收。
- 三份坏事件输入为 101 项、同一主键重复和标记越界。另有一次普通数大于总数的前提拒绝。四份违反保证的候选来自新旧实现与保证错配以及两种错误计数。退出 1 与 2 都检查无标准结果输出。
- `screen` 是外部驱动用于七个覆盖条件的示意。它不从实际平台发现缺失的记录。五份上游变体刻意绕过正常来源核对，展示当前局部判断的局限。负例不证明所有同类错误都能被捕获。

接手试验和数据取得的细节见[主章](39-application.md#handoff)。没有运行生产采集器、物理盘负载对照、独立 Checker 或正式 Agent 实验。
