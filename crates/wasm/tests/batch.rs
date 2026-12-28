#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod shared;

#[cfg(test)]
mod default_batch_spec {
    mod 画面を開いた直後に出す_batch_の入力とその構成を返す {
        use serde_json::Value;

        use crate::fixtures::{assert_fixture, read, spec};

        /// `make fixtures-write` は、環境変数 `WRITE_FIXTURES` を付けてこのテストを走らせる。
        #[test]
        fn 同値分割_引数なし_なら_fixtures_batch_default_の出力と同じで個数は整数で書く() {
            let output = slo_wasm::default_batch_spec();
            assert_fixture("batch/default/output.json", &output);
            assert!(
                output.contains(r#""input":{"records":1000000,"workers":3,"#),
                "{output}"
            );
        }

        #[test]
        fn 同値分割_引数なし_なら_構成は_fixtures_spec_default_batch_と同じ() {
            let response: Value =
                serde_json::from_str(&slo_wasm::default_batch_spec()).expect("JSON");
            let value = serde_json::from_value(response["value"]["spec"].clone()).ok();
            assert_eq!(value, Some(spec("default-batch")));
        }

        /// 応答の入力を `batch_spec` に渡すと、同じ応答が返る。画面は、URL に置いた入力をこうして読み戻す。
        #[test]
        fn 同値分割_応答の入力を_batch_spec_に渡す_なら_同じバイト列() {
            let output = slo_wasm::default_batch_spec();
            let response: Value = serde_json::from_str(&output).expect("JSON");
            let input = response["value"]["input"].to_string();
            assert_eq!(slo_wasm::batch_spec(&input), output);
            assert_eq!(
                format!(
                    "{}\n",
                    slo_wasm::batch_spec(&read("batch/default/input.json"))
                ),
                read("batch/default/output.json")
            );
        }
    }
}

#[cfg(test)]
mod batch_spec {
    use serde_json::{Value, json};

    fn response(input: &Value) -> Value {
        serde_json::from_str(&slo_wasm::batch_spec(&input.to_string())).expect("response is JSON")
    }

    /// 10 件を Worker 2 台が 5 件ごとの checkpoint で処理する。場面と上限は、テンプレートが決めるものと同じである。
    fn input() -> Value {
        let mut input = bare();
        input["scenarios"] = json!([
            { "load": "backlog", "faults": [] },
            {
                "load": "backlog",
                "faults": [{ "fault": "processorCrash", "at": { "kind": "sweep", "points": 8 } }],
            },
        ]);
        input["faults"] = json!({ "processor_crashes": 1, "store_failures": 0 });
        input
    }

    /// `input` から、場面と上限を省いたもの。
    fn bare() -> Value {
        json!({
            "records": 10,
            "workers": 2,
            "records_per_second": 1.0,
            "checkpoint_interval": 5,
            "start": 100.0,
            "deadline": 200.0,
            "visibility_timeout": null,
            "max_attempts": 3,
            "idempotent_write": true,
            "ack_before_write": false,
            "varying_service": false,
        })
    }

    fn with(field: &str, value: Value) -> Value {
        let mut input = input();
        input[field] = value;
        input
    }

    mod batch_の入力から_spec_を作り読んだ入力と一緒に返す {
        use serde_json::json;

        use super::{bare, input, response, with};
        use crate::fixtures::{assert_fixture, read};

        #[test]
        fn 同値分割_10件を2台で5件ごと_なら_item_が2個で処理時間5秒の_ok() {
            let response = response(&input());
            assert_eq!(response["kind"], "ok");
            assert_eq!(response["value"]["input"], input());
            assert_eq!(
                response["value"]["spec"]["workload"],
                json!({ "kind": "backlog", "items": 2, "start": 100.0 })
            );
            assert_eq!(
                response["value"]["spec"]["stage"]["pool"],
                json!({ "replicas": 2, "concurrency": 1, "service": { "kind": "fixed", "time": 5.0 } })
            );
        }

        #[test]
        fn 同値分割_checkpoint_が_null_と小数点つきの個数_なら_どちらも_ok() {
            assert_eq!(
                response(&with("checkpoint_interval", json!(null)))["kind"],
                "ok"
            );
            assert_eq!(response(&with("workers", json!(2.0)))["kind"], "ok");
        }

        /// 返事を先にすると、返したあとで Worker が止まったときに、書き込みが失われる。
        #[test]
        fn デシジョンテーブル_ack_を書き込みの前にする_あとにする_なら_before_effect_と処理の始めに書き込む_after_effect()
         {
            let before = response(&with("ack_before_write", json!(true)));
            assert_eq!(
                before["value"]["spec"]["stage"]["delivery"]["ack"],
                json!({ "kind": "beforeEffect" })
            );
            let after = response(&with("ack_before_write", json!(false)));
            assert_eq!(
                after["value"]["spec"]["stage"]["delivery"]["ack"],
                json!({ "kind": "afterEffect", "effect_at": 0.0 })
            );
        }

        /// 場面と上限は、省くか `null` にすると、テンプレートが決める。応答の入力には、決めたものを書く。画面は、そこから入力欄を作る。
        #[test]
        fn デシジョンテーブル_場面と上限を省く_null_にする_なら_テンプレートの2場面と上限を応答の入力に書く()
         {
            let mut null = bare();
            null["scenarios"] = json!(null);
            null["faults"] = json!(null);
            for given in [bare(), null] {
                let response = response(&given);
                assert_eq!(response["kind"], "ok");
                assert_eq!(response["value"]["input"], input());
                assert_eq!(response["value"]["spec"]["scenarios"], input()["scenarios"]);
                assert_eq!(response["value"]["spec"]["faults"], input()["faults"]);
            }
        }

        /// Storage の障害を 300 秒に起こす 1 場面と、停止 2 回、Storage の障害 1 回の上限。
        #[test]
        fn 同値分割_場面と上限を書く_なら_書いた場面と上限の_spec_で応答の入力も同じ() {
            let mut given = input();
            given["scenarios"] = json!([{
                "load": "backlog",
                "faults": [{ "fault": "storeFailure", "at": { "kind": "at", "time": 300.0 } }],
            }]);
            given["faults"] = json!({ "processor_crashes": 2, "store_failures": 1 });
            let response = response(&given);
            assert_eq!(response["kind"], "ok");
            assert_eq!(response["value"]["input"], given);
            assert_eq!(response["value"]["spec"]["scenarios"], given["scenarios"]);
            assert_eq!(response["value"]["spec"]["faults"], given["faults"]);
        }

        /// 場面の中身は、`Spec` の検証が確かめる。誤りの場所は、`Spec` の中の場所である。入力の場面と同じ名前になる。
        #[test]
        fn デシジョンテーブル_場面を空にする_上限を超える障害を書く_なら_場面の場所つきの誤り() {
            let empty = response(&with("scenarios", json!([])));
            assert_eq!(
                empty["error"]["errors"],
                json!([{ "path": "scenarios", "violation": { "kind": "noScenario" } }])
            );
            let over = response(&with(
                "scenarios",
                json!([{
                    "load": "backlog",
                    "faults": [{ "fault": "storeFailure", "at": { "kind": "at", "time": 300.0 } }],
                }]),
            ));
            assert_eq!(
                over["error"]["errors"],
                json!([{
                    "path": "scenarios[0].faults",
                    "violation": { "kind": "faultsExceedBounds", "fault": "storeFailure" },
                }])
            );
        }

        /// 目標と頻度は、書いた入力だけが持つ (ADR-0048)。書かなければ、応答の入力にも、構成にも現れない。
        #[test]
        fn デシジョンテーブル_目標と頻度を書かない_null_と書く_なら_応答の入力にも構成にも項目がない()
         {
            let mut null = input();
            null["on_time"] = json!(null);
            null["faults_per_year"] = json!(null);
            for given in [input(), null] {
                let response = response(&given);
                assert_eq!(response["kind"], "ok");
                assert_eq!(response["value"]["input"], input());
                assert_eq!(
                    response["value"]["spec"]["slos"],
                    json!([{ "kind": "completion", "deadline": 200.0 }])
                );
                assert_eq!(response["value"]["spec"].get("faults_per_year"), None);
            }
        }

        #[test]
        fn 同値分割_目標を0_99_頻度を年に12回と0_5回と書く_なら_構成の_slo_と頻度に同じ値があり応答の入力も同じ()
         {
            let mut given = input();
            given["on_time"] = json!(0.99);
            given["faults_per_year"] = json!({ "processor_crashes": 12.0, "store_failures": 0.5 });
            let response = response(&given);
            assert_eq!(response["kind"], "ok");
            assert_eq!(response["value"]["input"], given);
            assert_eq!(
                response["value"]["spec"]["slos"],
                json!([{ "kind": "completion", "deadline": 200.0, "on_time": 0.99 }])
            );
            assert_eq!(
                response["value"]["spec"]["faults_per_year"],
                given["faults_per_year"]
            );
        }

        /// 中身は、`Spec` の検証が確かめる。誤りの場所は、`Spec` の中の場所である。
        #[test]
        fn デシジョンテーブル_目標が百分率の99で頻度が負_なら_構成の中の場所で範囲の外() {
            let mut given = input();
            given["on_time"] = json!(99.0);
            given["faults_per_year"] = json!({ "processor_crashes": -1.0, "store_failures": 0.0 });
            assert_eq!(
                response(&given)["error"]["errors"],
                json!([
                    { "path": "slos[0].on_time", "violation": { "kind": "outOfRange", "expected": "ratio" } },
                    {
                        "path": "faults_per_year.processor_crashes",
                        "violation": { "kind": "outOfRange", "expected": "perYear" },
                    },
                ])
            );
        }

        /// 知らない項目は、場所つきで断る (ADR-0047)。入力の誤りと一緒に返す。
        #[test]
        fn デシジョンテーブル_知らない項目を書く_場面の中に書く_範囲の外の値と一緒に書く_なら_場所つきの誤り()
         {
            let unknown =
                |path: &str| json!({ "path": path, "violation": { "kind": "unknownField" } });
            let top = response(&with("record", json!(10)));
            assert_eq!(top["error"]["errors"], json!([unknown("record")]));
            let mut inside = input();
            inside["scenarios"][1]["faults"][0]["at"]["point"] = json!(8);
            assert_eq!(
                response(&inside)["error"]["errors"],
                json!([unknown("scenarios[1].faults[0].at.point")])
            );
            let mut both = with("record", json!(10));
            both["workers"] = json!(0);
            assert_eq!(
                response(&both)["error"]["errors"],
                json!([
                    unknown("record"),
                    { "path": "workers", "violation": { "kind": "zero" } },
                ])
            );
        }

        /// 項目を足す前に渡された URL には、この項目がない。そのまま開けるようにする。
        #[test]
        fn デシジョンテーブル_ack_の順番か処理時間のばらつきの項目がない入力_なら_既定の値として読み応答の入力には項目を書く()
         {
            for field in ["ack_before_write", "varying_service"] {
                let mut old = input();
                old.as_object_mut().expect("入力は object").remove(field);
                let response = response(&old);
                assert_eq!(response["kind"], "ok", "{field}");
                assert_eq!(response["value"]["input"][field], false, "{field}");
                assert_eq!(response["value"]["input"], input(), "{field}");
            }
        }

        /// 10 件を 2 台で 5 件ごと、毎秒 1 件。Item 1 つは 5 秒である。
        #[test]
        fn デシジョンテーブル_処理時間がばらつく_一定_なら_平均5秒の_exponential_と5秒の_fixed() {
            let varying = response(&with("varying_service", json!(true)));
            assert_eq!(
                varying["value"]["spec"]["stage"]["pool"]["service"],
                json!({ "kind": "exponential", "mean": 5.0 })
            );
            let steady = response(&with("varying_service", json!(false)));
            assert_eq!(
                steady["value"]["spec"]["stage"]["pool"]["service"],
                json!({ "kind": "fixed", "time": 5.0 })
            );
        }

        #[test]
        fn デシジョンテーブル_json_でない文字列と形の違う_json_なら_parse_spec_と同じ誤り() {
            for name in ["invalid-json", "wrong-shape"] {
                let input = read(&format!("spec/{name}/input.json"));
                let output = read(&format!("spec/{name}/output.json"));
                assert_eq!(
                    format!("{}\n", slo_wasm::batch_spec(&input)),
                    output,
                    "{name}"
                );
            }
        }

        /// `make fixtures-write` は、環境変数 `WRITE_FIXTURES` を付けてこのテストを走らせる。
        #[test]
        fn デシジョンテーブル_fixtures_batch_の既定でない入力_なら_期待する出力とバイト列が一致() {
            for name in [
                "all-errors",
                "exceeds-share",
                "too-many-items",
                "ack-before-write",
                "varying-service",
                "without-new-fields",
                "with-scenes",
                "with-frequencies",
                // 間隔が、Worker 1 台の担当分 (333,333.3 件) を割り切らない。担当分が 1 つの Item になり、仕事の量は全量のまま (ADR-0058)。
                "uneven-checkpoint",
            ] {
                let input = read(&format!("batch/{name}/input.json"));
                let output = slo_wasm::batch_spec(&input);
                assert_fixture(&format!("batch/{name}/output.json"), &output);
            }
        }
    }

    mod 断った項目の場所を入力の_field_の名前で返す {
        use serde_json::json;

        use super::{input, response, with};

        #[test]
        fn デシジョンテーブル_8つの項目がどれも範囲の外_なら_field_の名前と_kind_が項目の順に並ぶ()
        {
            let all_wrong = json!({
                "records": 0,
                "workers": 1.5,
                "records_per_second": -1,
                "checkpoint_interval": 0.5,
                "start": -1,
                "deadline": 40_000_000,
                "visibility_timeout": -1,
                "max_attempts": 11,
                "idempotent_write": false,
            });
            let out_of_range = |path: &str, expected: &str| json!({ "path": path, "violation": { "kind": "outOfRange", "expected": expected } });
            assert_eq!(
                response(&all_wrong),
                json!({ "kind": "err", "error": { "kind": "invalid", "errors": [
                    out_of_range("records", "records"),
                    out_of_range("workers", "count"),
                    out_of_range("records_per_second", "rate"),
                    out_of_range("checkpoint_interval", "records"),
                    out_of_range("start", "seconds"),
                    out_of_range("deadline", "seconds"),
                    out_of_range("visibility_timeout", "seconds"),
                    out_of_range("max_attempts", "attempts"),
                ] } })
            );
        }

        #[test]
        fn デシジョンテーブル_worker_が0台と間隔が担当分を超える_なら_zero_と_exceeds_share() {
            let invalid = |path: &str, kind: &str| {
                json!({ "kind": "err", "error": { "kind": "invalid", "errors": [
                    { "path": path, "violation": { "kind": kind } },
                ] } })
            };
            let mut zero_workers = with("checkpoint_interval", json!(null));
            zero_workers["workers"] = json!(0);
            assert_eq!(response(&zero_workers), invalid("workers", "zero"));
            assert_eq!(
                response(&with("checkpoint_interval", json!(6))),
                invalid("checkpoint_interval", "exceedsShare")
            );
        }

        #[test]
        fn 同値分割_item_が100万個を超える_なら_spec_の中の場所() {
            let mut too_many = input();
            too_many["records"] = json!(3_000_003);
            too_many["checkpoint_interval"] = json!(1);
            assert_eq!(
                response(&too_many)["error"]["errors"],
                json!([{
                    "path": "workload.items",
                    "violation": { "kind": "outOfRange", "expected": "count" },
                }])
            );
        }
    }

    mod json_にして戻すと元の値に等しい {
        use proptest::collection;
        use proptest::option;
        use proptest::prelude::*;
        use slo_wasm::dto::{
            BatchInput, Fault, FaultBounds, FaultTime, FaultsPerYear, Load, Number, Scenario,
            TimedFault,
        };

        use crate::shared::config;

        fn number() -> impl Strategy<Value = Number> {
            prop_oneof![
                any::<u32>().prop_map(Number::Integer),
                // 整数に等しい小数は、読み戻すと整数になる。
                any::<f64>()
                    .prop_filter("有限で整数でない", |float| float.is_finite()
                        && float.fract() != 0.0)
                    .prop_map(Number::Float),
            ]
        }

        fn finite() -> impl Strategy<Value = f64> {
            any::<f64>().prop_filter("有限", |float| float.is_finite())
        }

        fn scenario() -> impl Strategy<Value = Scenario> {
            let at = prop_oneof![
                finite().prop_map(|time| FaultTime::At { time }),
                number().prop_map(|points| FaultTime::Sweep { points }),
            ];
            let fault = prop_oneof![Just(Fault::ProcessorCrash), Just(Fault::StoreFailure)];
            let load = prop_oneof![Just(Load::Normal), Just(Load::Peak), Just(Load::Backlog)];
            (
                load,
                collection::vec(
                    (fault, at).prop_map(|(fault, at)| TimedFault { fault, at }),
                    0..3,
                ),
            )
                .prop_map(|(load, faults)| Scenario { load, faults })
        }

        fn bounds() -> impl Strategy<Value = FaultBounds> {
            (number(), number()).prop_map(|(processor_crashes, store_failures)| FaultBounds {
                processor_crashes,
                store_failures,
            })
        }

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_任意の入力_なら_元の値と等しい(
                (records, workers, max_attempts) in (number(), number(), number()),
                checkpoint_interval in option::of(number()),
                (records_per_second, start, deadline) in (finite(), finite(), finite()),
                visibility_timeout in option::of(finite()),
                (idempotent_write, ack_before_write, varying_service) in any::<(bool, bool, bool)>(),
                scenarios in option::of(collection::vec(scenario(), 0..3)),
                faults in option::of(bounds()),
                on_time in option::of(finite()),
                rates in option::of((finite(), finite())),
            ) {
                let input = BatchInput {
                    records,
                    workers,
                    records_per_second,
                    checkpoint_interval,
                    start,
                    deadline,
                    visibility_timeout,
                    max_attempts,
                    idempotent_write,
                    ack_before_write,
                    varying_service,
                    scenarios,
                    faults,
                    on_time,
                    faults_per_year: rates.map(|(processor_crashes, store_failures)| FaultsPerYear {
                        processor_crashes,
                        store_failures,
                    }),
                };
                let json = serde_json::to_string(&input).expect("input is JSON");
                prop_assert_eq!(serde_json::from_str::<BatchInput>(&json).ok(), Some(input));
            }
        }
    }
}
