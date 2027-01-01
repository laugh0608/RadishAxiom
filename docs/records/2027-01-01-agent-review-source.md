---
maintenance: frozen
status: done
---

# 查阅复盘单第一步 · 两份合成窗口的来源核对

2027-01-01 · [最小开发计划](../agent-review-demo-plan.md#steps) · [运行与换资料](../../crates/axiom-ir/examples/rax/review/README.md) · [收官章反例](language-design/40-demo.md#counterexample)

起点 `e76d645`，macOS arm64，Python 3.14.5。只使用仓内公开合成资料。完成来源核对和进程回归，两段应用源码的接入、完整复盘页、独立接手与实际收益均未验收。

## 材料与重放

窗口一按[第 39 章直接执行的事件表](language-design/39-application.md#rehearsal)手写。窗口二按[第 40 章 J/K 的八次请求](language-design/40-demo.md#handoff)和[两段读取的安排](../agent-review-demo-plan.md#两份记录怎么准备)手写。各自的清单和导出分开保存，均未接入真实日志。[驱动](../../scripts/agent-review.py)不读取[独立进程回归](../../scripts/test-agent-review.py)中的手写预期。

```sh
demo=crates/axiom-ir/examples/rax/review
python3 -B scripts/agent-review.py "$demo/first"
python3 -B scripts/agent-review.py "$demo/second"
python3 -B scripts/test-agent-review.py -v
```

两份资料均退出 0，错误流为空。W01 收到 12 条、可比 12 条。W02 收到 8 条、可比 8 条。两套事件号重叠，W01 的 E07 必做，W02 的 E07 普通。用例逐字核对完整输出和全部必做项，另核对手写查询条件，避免两份文件同时偏离题意。

## 不能只查统计数字

在临时目录分别修改窗口一的 `events.json`，保持 `source.json` 不变。以下各次标准输出都为空。诊断节选自实际错误流。

| 改动 | 退出 | 观察 |
|---|---:|---|
| 交换 E04、E05 用途 | 2 | E04 用途冲突 |
| E01 换为 E99 | 2 | 事件身份不符，缺少 E01，多出 E99 |
| E10 组号改为 A | 2 | E10 分组不符 |
| 同时将 E01 的实收版本和 E02 的用途置空，E05 标为失败 | 3 | 收到 12 条，可比 9 条，缺口 3 条。E05 仍为必做复核，注明未完成 |

15 项进程回归通过。另覆盖目录改名和串窗、原序与身份、同条件拆组、不同片段合组、查询条件与命中状态矛盾、无资料与确认空、全不可比、混合缺口和整批截断。检查重复 JSON 字段、非法类型、短号、层数、文件类型、64 KiB 与 100 条边界、合成标记不回显及输出中断。

## 结论范围

结果表示所给两份材料在这些检查下能否对应。可见成员、版本和权限都是合成声明，未核验实际文件系统。能发现同版同条件成功搜索的命中状态冲突，不能单凭清单辨别一次搜索的答复是否真实。没有读写设备计量，也未发起求解、生成 Evidence 或进行独立 Checker 复核。

来源核对能接受 100 条合格记录，不保证下游能完成计算。[同组百条的两个资源拒绝](language-design/39-application.md#counts)仍留给后续接入回归，原限额不变。
