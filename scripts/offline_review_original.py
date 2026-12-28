"""用既有合成库存和进程输出核对 compare 的原保证附加段。"""
import json


FLAG = "--check-original-guarantees"
HEADING = "\n用原保证复核本次候选输出\n"
RULE = ("--require-sensitive", "items", "stock")


def protected(run, files, report, rules=()):
    """无论哪一侧含非公开声明，开启复核后仍只能看到同一份结构报告。"""
    assert "仅列结构差异" in report
    assert all(text not in report for text in (
        HEADING, "取表所用候选目标", "原保证目标", "本次输出", "路径 expression",
        "items", "sku", "stock", "catalog", '"A"', "order_id", "net_cents",
    ))
    assert run("compare", FLAG, *rules, *files) == report
    if rules:
        assert run("compare", *rules, FLAG, *files) == report


def stock(run, tmp, candidate, goals, observations):
    # 既有 exercise 已独立核对 P2 和逐目标 replay。用该次二进制的观察摘要，
    # 不把入口源文件变动前的生成器身份当作本轮预期。
    baseline, fixed = candidate("baseline"), candidate("fixed")
    world = tmp / "stock-baseline.world.jcs"
    contract, = (c["id"] for c in json.loads(baseline.read_bytes())["contracts"]
                 if c["definition"]["role"] == "guarantee")
    goal = goals["baseline"]
    for variant in ("fixed", "weak", "narrow", "pre-fault"):
        files = (baseline, candidate(variant), world)
        main = run("compare", *files)
        assert HEADING not in main
        review = run("compare", FLAG, *files)
        if variant in ("narrow", "pre-fault"):
            assert review == main, variant
            continue
        section = (
            HEADING
            + "仅限本次输入，保留两侧各自的观察，不能据此认定修复或契约等价。\n"
            + f"取表所用候选目标 {goals[variant]}，观察 {observations[variant]}\n"
            + f"原保证目标 {goal}，契约 {contract}\n"
        )
        if variant == "fixed":
            assert "实现修正" in main
            section += "本次输出满足这项原保证。\n"
        else:
            # 在售且库存为零的 A 仍须出现。削弱后的候选保证已不再要求该行。
            assert "保证削弱" in main and "实现修正" not in main
            section += (
                "本次输出违反这项原保证。\n"
                f"义务 {goal}，契约 {contract}\n"
                "路径 expression/body/then/none\n"
                '输入 "items" 的 "sku" = "A"，输出 "catalog" 缺少该键对应的行\n'
            )
        assert review == main + section, variant

    sensitive = candidate("sensitive")
    hidden = (sensitive, sensitive, tmp / "stock-sensitive.world.jcs")
    for rules in ((), RULE):
        protected(run, hidden, run("compare", *rules, *hidden), rules)
    absent = tmp / "absent"
    assert not absent.exists()
    for side, left, right in (("原始", baseline, sensitive), ("候选", sensitive, baseline)):
        # 主脚本的 run 会将原命令报错与开关在前的报错逐字比对。再核对相反次序。
        expected = f"{side} 敏感字段漏标 1 项，未读取输入世界"
        default = run("compare", *RULE, left, right, absent, error=expected)
        assert run("compare", *RULE, FLAG, left, right, absent, error=expected) == default

    assert FLAG in run("--help")
    for args in (
        ("compare", FLAG, FLAG, baseline, fixed, world),
        ("compare", FLAG, *RULE, FLAG, *hidden),
        ("compare", baseline, FLAG, fixed, world),
        ("compare", baseline, fixed, FLAG, world),
        ("compare", baseline, fixed, world, FLAG),
        ("compare", FLAG, baseline, fixed),
        ("compare", FLAG + "=true", baseline, fixed, world),
        (FLAG, "compare", baseline, fixed, world),
        ("inspect", FLAG, baseline),
        ("replay", FLAG, baseline, world, "--profile", "axiom-p4-map-filter-replay-v0.1", "--target", goal),
        ("batch", FLAG, world, baseline),
    ):
        run(*args, error="用法")
