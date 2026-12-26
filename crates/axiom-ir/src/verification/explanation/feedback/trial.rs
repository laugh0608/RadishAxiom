//! 试读材料仅用这两份独立合成程序。Debug 供仓内对照，无序列化契约。
use super::*;
use ReplayProfile::{MapFilterJoinV0_2, MapFilterV0_1};

const KITS: &str = "type Qty = Int<0..=99>
table Kits key(code) capacity(4) { code: public Text, main_qty: public Qty, spare: public Qty }
table Packs key(code) capacity(4) { code: public Text, pieces: public Qty }
transform pack(kits: Kits) -> packs: Packs effects []
ensures { forall k in kits {
    packs.must_find(k.code).pieces == k.main_qty + k.spare
} }
{
    return kits.map(k => { k.code, pieces: k.main_qty + k.spare })
}";

const RADIO: &str =
    "table Radios key(serial) capacity(4) { serial: public Text, band: public Text }
table Stations key(call) capacity(4) { call: public Text, band: public Text }
table Signals key(serial) capacity(4) { serial: public Text, channel: public Text }
transform tune(radios: Radios, stations: Stations) -> signals: Signals effects []
ensures { forall r in radios { signals.must_find(r.serial).channel == r.band } }
{
    return radios.lookup_join(stations, (r, s) => r.band == s.band,
        (r, s) => { serial: r.serial, channel: s.band })
}";

#[test]
fn independent_reading() {
    let kits = r#"{"kits":[{"code":"K7","main_qty":"80","spare":"30"}]}"#;
    let radios = r#"{"radios":[{"serial":"R6","band":"FM"}],
        "stations":[{"call":"N1","band":"FM"},{"call":"N4","band":"FM"}]}"#;
    let unique = radios.replace(r#""N1","band":"FM""#, r#""N1","band":"AM""#);
    let guarded = KITS.replace(
        "ensures {",
        "requires { forall k in kits { k.spare <= k.main_qty } }\nensures {",
    );
    for (name, run) in [
        ("A", Run::new(KITS, kits, MapFilterV0_1)),
        ("B", Run::new(RADIO, radios, MapFilterJoinV0_2)),
        (
            "C",
            Run::new(RADIO, &radios.replacen("FM", "AM", 1), MapFilterJoinV0_2),
        ),
        ("D", Run::new(RADIO, &unique, MapFilterJoinV0_2)),
        (
            "E",
            Run::new(&guarded, &kits.replace("30", "90"), MapFilterV0_1),
        ),
        (
            "F",
            Run::new(&guarded, &kits.replace("30", "101"), MapFilterV0_1),
        ),
    ] {
        let selected = run.collect(&[ContractGuarantee, NumericRange, RowCoverage]);
        let (facts, report) = run.review(&selected, 16_384).unwrap();
        let guarantee = facts.iter().find(|f| f.kind == ContractGuarantee).unwrap();
        let coverage = facts.iter().find(|f| f.kind == RowCoverage).unwrap();
        if matches!(name, "E" | "F") {
            let expected = if name == "E" {
                PreRejected
            } else {
                InputRejected
            };
            assert_eq!(facts.len(), 4);
            assert!(facts.iter().all(|f| f.outcome == expected));
            assert_eq!(report.matches("未检查目标").count(), 4);
            assert!(!report.contains("零实例") && !report.contains("未就绪"));
            if name == "E" {
                assert_eq!(guarantee.related, Some(("前提", 5, 12)));
                assert!(report.contains("相关前提 5:12"));
            } else {
                assert!(report.contains("行下标（从 0 起）[0]，字段路径 [\"spare\"]"));
            }
        } else if name == "D" {
            assert_eq!(guarantee.finding, Finding::GuaranteeHeld);
            assert_eq!(coverage.finding, Finding::Ready);
            assert!(!report.contains("N4") && guarantee.related.is_none());
        } else {
            assert!(matches!(coverage.finding, Finding::NotReady(_)));
            if name != "A" {
                assert_eq!(guarantee.related, Some(("连接条件", 7, 51)));
                assert!(report.contains("相关连接条件 7:51"));
            }
            match name {
                "A" => {
                    assert!(matches!(
                        guarantee.finding,
                        Finding::ProgramRange {
                            range_target: Some(_),
                            ..
                        }
                    ));
                    assert!(facts.iter().any(|f| f.finding == Finding::Instances(0)));
                    assert!(report.contains("数学值 110 超出闭区间 [0, 99]"));
                }
                "B" => assert!(matches!(
                    guarantee.finding,
                    Finding::JoinFault { matches: 2, .. }
                )),
                "C" => assert!(matches!(
                    guarantee.finding,
                    Finding::JoinFault { matches: 0, .. }
                )),
                _ => unreachable!(),
            }
        }
        let mut debug = Report {
            body: String::new(),
            limit: 16_384,
        };
        run.write_scope(&mut debug).unwrap();
        writeln!(debug, "{facts:#?}").unwrap();
        println!(
            "--- facts {name}\n{}--- review {name}\n{report}--- end",
            debug.body
        );
    }
}
