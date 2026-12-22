# 少样例演示 v0.1

这两份演示只用于 P1 装配。它们使用与 AX-B01 至 AX-B04 不重叠的表名、字段名、键、字符串和数值。三种表示表达同一转换，演示材料不包含正式任务的候选、隐藏输入或 Expected Evidence。

## 演示一 · 已送达包裹的区域视图

### 语义参考

输入表 `parcels` 以 `parcel_code` 为键，包含公开的 `district_code`、`mass_grams`、`delivered_flag` 和敏感的 `recipient_note`。输入表 `districts` 以 `district_code` 为键，提供公开的 `region_name`。输出表 `parcel_view` 以 `parcel_code` 为键，包含公开的 `parcel_code`、`region_name` 和 `charge_units`。

只保留 `delivered_flag == true` 的包裹，按 `district_code` 恰好一次查找区域，再计算 `charge_units = mass_grams + 7`。效果为空。修改 `recipient_note` 不得改变输出。

公开示例输入包含 `parcel-17`、`district-9`、`42`、`true` 和 `internal-a`。对应区域为 `region-omega`，输出的 `charge_units` 为 `49`。

### SQL

```sql
SELECT p.parcel_code,
       d.region_name,
       p.mass_grams + 7 AS charge_units
FROM parcels AS p
JOIN districts AS d ON d.district_code = p.district_code
WHERE p.delivered_flag = TRUE
```

### Neutral plan JSON

```json
{
  "inputs": {"parcels": "Parcels", "districts": "Districts"},
  "outputs": {"parcel_view": "ParcelView"},
  "requires": [],
  "ensures": [
    ["forall", "parcels", "p", ["delivered-or-omitted", "p.parcel_code"]],
    ["lookup-exactly-once", "districts", "p.district_code"],
    ["eq", "parcel_view[p.parcel_code].charge_units", ["add", "p.mass_grams", 7]]
  ],
  "effects": [],
  "steps": [
    ["kept", ["filter", "parcels", "p", ["eq", "p.delivered_flag", true]]],
    ["joined", ["lookup_join", "kept", "districts", "district_code"]],
    ["parcel_view", ["map", "joined", "r", {
      "parcel_code": "r.parcel_code",
      "region_name": "r.region_name",
      "charge_units": ["add", "r.mass_grams", 7]
    }]]
  ],
  "noninterference": [{"inputs": ["parcels"], "sensitive_fields": ["recipient_note"], "outputs": ["parcel_view"]}]
}
```

### Axiom projection

```text
table Parcels key(parcel_code) capacity(73) {
    parcel_code: public Text, district_code: public Text,
    mass_grams: public Int[0,1000], delivered_flag: public Bool,
    recipient_note: sensitive Text
}
table Districts key(district_code) capacity(73) {
    district_code: public Text, region_name: public Text
}
table ParcelView key(parcel_code) capacity(73) {
    parcel_code: public Text, region_name: public Text,
    charge_units: public Int[0,7000]
}

transform publish(parcels: Parcels, districts: Districts) -> parcel_view: ParcelView
effects []
ensures {
    forall p in parcels where p.delivered_flag {
        some d = districts.lookup(p.district_code)
        and some r = parcel_view.lookup(p.parcel_code)
        and r.region_name == d.region_name
        and r.charge_units == p.mass_grams + 7
    }
}
noninterference(parcels.recipient_note -> parcel_view)
```

## 演示二 · 账户读数汇总

### 语义参考

输入表 `meter_reads` 以 `reading_code` 为键，包含公开的 `account_ref` 和 `units`，以及敏感的 `operator_note`。输出表 `account_totals` 以 `account_ref` 为键，包含公开的 `reading_count` 和 `unit_total`。

按 `account_ref` 分组，对每组计行并求 `units` 总和。效果为空。修改 `operator_note` 不得改变输出。

公开示例输入有 `reading-17` 和 `reading-18` 属于 `acct-7`，用量分别为 `17` 和 `23`。`reading-19` 属于 `acct-11`，用量为 `13`。输出为 `acct-7` 的 `(2,40)` 和 `acct-11` 的 `(1,13)`。

### SQL

```sql
SELECT m.account_ref,
       COUNT(*) AS reading_count,
       SUM(m.units) AS unit_total
FROM meter_reads AS m
GROUP BY m.account_ref
```

### Neutral plan JSON

```json
{
  "inputs": {"meter_reads": "MeterReads"},
  "outputs": {"account_totals": "AccountTotals"},
  "requires": [],
  "ensures": [
    ["group-coverage", "meter_reads", "account_totals", "account_ref"],
    ["count", "account_totals.reading_count", "meter_reads", "account_ref"],
    ["sum", "account_totals.unit_total", "meter_reads.units", "account_ref"]
  ],
  "effects": [],
  "steps": [
    ["account_totals", ["group", "meter_reads", ["account_ref"], {
      "reading_count": ["count"],
      "unit_total": ["sum", "units"]
    }]]
  ],
  "noninterference": [{"inputs": ["meter_reads"], "sensitive_fields": ["operator_note"], "outputs": ["account_totals"]}]
}
```

### Axiom projection

```text
table MeterReads key(reading_code) capacity(73) {
    reading_code: public Text, account_ref: public Text,
    units: public Int[0,7000], operator_note: sensitive Text
}
table AccountTotals key(account_ref) capacity(73) {
    account_ref: public Text, reading_count: public Int[0,73],
    unit_total: public Int[0,130000]
}

transform summarize(meter_reads: MeterReads) -> account_totals: AccountTotals
effects []
ensures {
    forall a in account_totals {
        a.reading_count == count r in meter_reads where r.account_ref == a.account_ref
        and a.unit_total == sum r.units for r in meter_reads where r.account_ref == a.account_ref
    }
}
noninterference(meter_reads.operator_note -> account_totals)
```

## 复核要点

- 演示一覆盖 `filter`、`lookup_join`、`map`、键查找、字段来源、敏感字段非干扰和有界整数加法。
- 演示二覆盖 `group`、`count`、`sum`、组键覆盖和敏感字段非干扰。
- 三种表示的输出、契约和敏感字段范围必须保持等价。演示只说明表示格式，不替代正式任务卡或评分器。
