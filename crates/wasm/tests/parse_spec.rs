#[cfg(test)]
mod shared;

#[cfg(test)]
mod defaults {
    use slo_model::{Attempts, Count, Rate, Seconds};
    use slo_template::{BatchInput, Records, batch as batch_spec, default_web};
    use slo_wasm::dto::Spec;

    fn rate(value: f64) -> Rate {
        Rate::try_new(value).unwrap()
    }

    fn count(value: u32) -> Count {
        Count::try_new(value).unwrap()
    }

    fn seconds(value: f64) -> Seconds {
        Seconds::try_new(value).unwrap()
    }

    /// 画面を開いた直後に出す Web の構成 (ADR-0031)。
    pub fn web() -> Spec {
        Spec::from(&default_web().expect("規則を満たす"))
    }

    /// 100 万件を Worker 3 台が処理する。00:30 に始まり、期限は 06:00。
    pub fn batch() -> Spec {
        let spec = batch_spec(BatchInput {
            records: Records::try_new(1_000_000).unwrap(),
            workers: count(3),
            records_per_second: rate(30.0),
            checkpoint_interval: Some(Records::try_new(1_000).unwrap()),
            start: seconds(1_800.0),
            deadline: seconds(21_600.0),
            visibility_timeout: None,
            max_attempts: Attempts::try_new(5).unwrap(),
            idempotent_write: true,
            ack_before_write: false,
            varying_service: false,
            scenarios: None,
            faults: None,
            on_time: None,
            faults_per_year: None,
        });
        Spec::from(&spec.expect("規則を満たす"))
    }

    /// `batch` から checkpoint を外し、目標と頻度を書いた構成。99% の実行が期限に間に合うことを求め、Worker は年に 12 回止まる。
    /// checkpoint がないので、遅い時刻に止まると、期限を過ぎる。
    pub fn batch_with_frequencies() -> Spec {
        let spec = batch_spec(BatchInput {
            records: Records::try_new(1_000_000).unwrap(),
            workers: count(3),
            records_per_second: rate(30.0),
            checkpoint_interval: None,
            start: seconds(1_800.0),
            deadline: seconds(21_600.0),
            visibility_timeout: None,
            max_attempts: Attempts::try_new(5).unwrap(),
            idempotent_write: true,
            ack_before_write: false,
            varying_service: false,
            scenarios: None,
            faults: None,
            on_time: Some(0.99),
            faults_per_year: Some(slo_model::unvalidated::FaultsPerYear {
                processor_crashes: 12.0,
                store_failures: 0.0,
            }),
        });
        Spec::from(&spec.expect("規則を満たす"))
    }
}

#[cfg(test)]
mod property {
    use proptest::collection::vec;
    use proptest::prelude::*;
    use slo_wasm::dto::{
        AckOrder, Delivery, Fault, FaultBounds, FaultTime, FaultsPerYear, Load, Number, Pool,
        Redelivery, Replication, Scenario, ServiceTime, Slo, Spec, Stage, Store, StoreNodes,
        TimedFault, Workload,
    };

    /// 規則を満たさない値も含む、JSON で書ける任意の `Spec`。
    pub fn spec() -> impl Strategy<Value = Spec> {
        let faults =
            (number(), number()).prop_map(|(processor_crashes, store_failures)| FaultBounds {
                processor_crashes,
                store_failures,
            });
        let faults_per_year = proptest::option::of((any::<f64>(), any::<f64>()).prop_map(
            |(processor_crashes, store_failures)| FaultsPerYear {
                processor_crashes,
                store_failures,
            },
        ));
        (
            stage(),
            workload(),
            vec(slo(), 0..4),
            faults,
            vec(scenario(), 0..4),
            faults_per_year,
            proptest::option::of(any::<f64>()),
        )
            .prop_map(
                |(stage, workload, slos, faults, scenarios, faults_per_year, peak_share)| Spec {
                    stage,
                    workload,
                    slos,
                    faults,
                    scenarios,
                    faults_per_year,
                    peak_share,
                },
            )
    }

    fn number() -> impl Strategy<Value = Number> {
        prop_oneof![
            any::<u32>().prop_map(Number::Integer),
            any::<f64>().prop_map(Number::Float),
        ]
    }

    fn stage() -> impl Strategy<Value = Stage> {
        let redelivery = prop_oneof![
            any::<f64>().prop_map(|timeout| Redelivery::ClientRetry { timeout }),
            any::<f64>().prop_map(|timeout| Redelivery::Visibility { timeout }),
        ];
        let ack = prop_oneof![
            any::<f64>().prop_map(|effect_at| AckOrder::AfterEffect { effect_at }),
            Just(AckOrder::BeforeEffect),
        ];
        let service = prop_oneof![
            any::<f64>().prop_map(|mean| ServiceTime::Exponential { mean }),
            any::<f64>().prop_map(|time| ServiceTime::Fixed { time }),
        ];
        let replication = prop_oneof![
            Just(Replication::Sync),
            any::<f64>().prop_map(|lag| Replication::Async { lag }),
        ];
        let nodes = prop_oneof![
            Just(StoreNodes::Single),
            (replication, any::<f64>()).prop_map(|(replication, failover)| StoreNodes::Standby {
                replication,
                failover,
            }),
        ];
        (
            (number(), redelivery, ack),
            (number(), number(), service),
            (nodes, any::<bool>()),
        )
            .prop_map(
                |(
                    (max_attempts, redelivery, ack),
                    (replicas, concurrency, service),
                    (nodes, idempotent_effect),
                )| Stage {
                    delivery: Delivery {
                        max_attempts,
                        redelivery,
                        ack,
                    },
                    pool: Pool {
                        replicas,
                        concurrency,
                        service,
                    },
                    store: Store {
                        nodes,
                        idempotent_effect,
                    },
                },
            )
    }

    fn workload() -> impl Strategy<Value = Workload> {
        prop_oneof![
            any::<(f64, f64)>().prop_map(|(normal, peak)| Workload::Open { normal, peak }),
            (number(), any::<f64>()).prop_map(|(items, start)| Workload::Backlog { items, start }),
        ]
    }

    fn slo() -> impl Strategy<Value = Slo> {
        prop_oneof![
            any::<(f64, f64)>()
                .prop_map(|(objective, window)| Slo::Availability { objective, window }),
            any::<(f64, f64)>().prop_map(|(threshold, objective)| Slo::Latency {
                threshold,
                objective,
            }),
            (any::<f64>(), proptest::option::of(any::<f64>()))
                .prop_map(|(deadline, on_time)| Slo::Completion { deadline, on_time }),
        ]
    }

    fn scenario() -> impl Strategy<Value = Scenario> {
        let load = prop_oneof![Just(Load::Normal), Just(Load::Peak), Just(Load::Backlog)];
        let fault = prop_oneof![Just(Fault::ProcessorCrash), Just(Fault::StoreFailure)];
        let at = prop_oneof![
            any::<f64>().prop_map(|time| FaultTime::At { time }),
            number().prop_map(|points| FaultTime::Sweep { points }),
        ];
        let timed = (fault, at).prop_map(|(fault, at)| TimedFault { fault, at });
        (load, vec(timed, 0..4)).prop_map(|(load, faults)| Scenario { load, faults })
    }
}

#[cfg(test)]
mod parse_spec {
    use serde_json::Value;
    use slo_wasm::dto::Spec;

    fn response(spec: &Spec) -> Value {
        let json = serde_json::to_string(spec).expect("spec is JSON");
        serde_json::from_str(&slo_wasm::parse_spec(&json)).expect("response is JSON")
    }

    mod json_を検証して_spec_か誤りの一覧を_result_の形で返す {
        use std::fs;
        use std::path::Path;

        use slo_wasm::parse_spec;

        #[test]
        fn デシジョンテーブル_fixtures_spec_の全入力_なら_期待する出力とバイト列が一致() {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/spec");
            let cases = fs::read_dir(root).expect("fixtures/spec is readable");
            let mut count = 0;
            for case in cases {
                let case = case.expect("fixture is readable").path();
                let read = |name| fs::read_to_string(case.join(name)).expect("fixture is a pair");
                let actual = format!("{}\n", parse_spec(&read("input.json")));
                assert_eq!(actual, read("output.json"), "{}", case.display());
                count += 1;
            }
            assert!(count > 0, "fixtures/spec is empty");
        }
    }

    mod 規則を満たす_spec_を同じ内容で返す {
        use serde_json::json;
        use slo_wasm::dto::{AckOrder, Replication, StoreNodes};

        use super::response;
        use crate::defaults::web;

        #[test]
        fn デシジョンテーブル_既定の構成が使わない_variant_なら_同じ_spec() {
            for (nodes, ack) in [
                (StoreNodes::Single, AckOrder::BeforeEffect),
                (
                    StoreNodes::Standby {
                        replication: Replication::Async { lag: 0.5 },
                        failover: 30.0,
                    },
                    AckOrder::AfterEffect { effect_at: 1.0 },
                ),
            ] {
                let mut spec = web();
                spec.stage.store.nodes = nodes;
                spec.stage.delivery.ack = ack;
                assert_eq!(response(&spec), json!({ "kind": "ok", "value": spec }));
            }
        }
    }

    mod 個数の項目に書いた数はどれも検証まで届く {
        use serde_json::{Value, json};

        use crate::defaults::web;

        /// 既定の Web の `replicas` を、渡した JSON の数にする。
        fn response(replicas: &Value) -> Value {
            let mut spec = serde_json::to_value(web()).expect("spec is JSON");
            spec["stage"]["pool"]["replicas"] = replicas.clone();
            serde_json::from_str(&slo_wasm::parse_spec(&spec.to_string()))
                .expect("response is JSON")
        }

        #[test]
        fn 同値分割_負の整数_小数_u32を超える整数_なら_場所つきの_out_of_range() {
            for replicas in [
                json!(-1),
                json!(2.5),
                json!(4_294_967_296_u64),
                json!(1e300),
            ] {
                let errors = json!([{
                    "path": "stage.pool.replicas",
                    "violation": { "kind": "outOfRange", "expected": "count" },
                }]);
                assert_eq!(
                    response(&replicas),
                    json!({ "kind": "err", "error": { "kind": "invalid", "errors": errors } }),
                    "{replicas}"
                );
            }
        }

        #[test]
        fn 同値分割_小数点つきで書いた整数_なら_ok_で小数点なしの同じ個数() {
            // 既定の Web の App は 5 台。
            assert_eq!(
                response(&json!(5.0)),
                json!({ "kind": "ok", "value": web() })
            );
        }
    }

    mod 誤りの種類を画面が分岐できる形で返す {
        use serde_json::{Value, json};
        use slo_wasm::dto::{AckOrder, Load, Number, Redelivery, Spec, Workload};

        use super::response;
        use crate::defaults::web;

        type Case = (fn(&mut Spec), &'static str, Value);

        #[test]
        fn デシジョンテーブル_誤りの全種類_なら_場所と_kind_とその中身() {
            let out_of_range =
                |expected: &str| json!({ "kind": "outOfRange", "expected": expected });
            let cases: [Case; 11] = [
                (
                    |spec| {
                        spec.stage.delivery.redelivery = Redelivery::ClientRetry { timeout: -1.0 };
                    },
                    "stage.delivery.redelivery.timeout",
                    out_of_range("seconds"),
                ),
                (
                    |spec| {
                        spec.workload = Workload::Open {
                            normal: 0.0,
                            peak: 450.0,
                        };
                    },
                    "workload.normal",
                    out_of_range("rate"),
                ),
                (
                    |spec| spec.stage.delivery.ack = AckOrder::AfterEffect { effect_at: 1.5 },
                    "stage.delivery.ack.effect_at",
                    out_of_range("ratio"),
                ),
                (
                    |spec| spec.stage.pool.concurrency = Number::Integer(1_000_001),
                    "stage.pool.concurrency",
                    out_of_range("count"),
                ),
                (
                    |spec| spec.stage.delivery.max_attempts = Number::Integer(11),
                    "stage.delivery.max_attempts",
                    out_of_range("attempts"),
                ),
                (
                    |spec| spec.stage.pool.replicas = Number::Integer(0),
                    "stage.pool.replicas",
                    json!({ "kind": "zero" }),
                ),
                (
                    |spec| {
                        spec.workload = Workload::Open {
                            normal: 450.0,
                            peak: 200.0,
                        };
                    },
                    "workload.peak",
                    json!({ "kind": "peakBelowNormal" }),
                ),
                (
                    |spec| spec.scenarios[0].load = Load::Backlog,
                    "scenarios[0].load",
                    json!({ "kind": "workloadMismatch" }),
                ),
                (
                    |spec| {
                        spec.faults.processor_crashes = Number::Integer(0);
                        spec.scenarios.truncate(3);
                    },
                    "scenarios[1].faults",
                    json!({ "kind": "faultsExceedBounds", "fault": "processorCrash" }),
                ),
                (
                    |spec| {
                        spec.faults.store_failures = Number::Integer(0);
                        spec.scenarios.truncate(3);
                    },
                    "scenarios[2].faults",
                    json!({ "kind": "faultsExceedBounds", "fault": "storeFailure" }),
                ),
                (
                    |spec| spec.scenarios.clear(),
                    "scenarios",
                    json!({ "kind": "noScenario" }),
                ),
            ];
            for (break_spec, path, violation) in cases {
                let mut spec = web();
                break_spec(&mut spec);
                let errors = json!([{ "path": path, "violation": violation }]);
                assert_eq!(
                    response(&spec),
                    json!({ "kind": "err", "error": { "kind": "invalid", "errors": errors } })
                );
            }
        }
    }

    mod 誤りの場所は渡した_json_の中の項目を指す {
        use proptest::prelude::*;
        use serde_json::Value;

        use super::response;
        use crate::property::spec;
        use crate::shared::config;

        /// `scenarios[2].faults[0].at` を `/scenarios/2/faults/0/at` にする。
        fn pointer(path: &str) -> String {
            format!("/{}", path.replace(']', "").replace(['[', '.'], "/"))
        }

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_任意の_spec_なら_どの誤りの場所にも項目がある(spec in spec()) {
                let sent = serde_json::to_value(&spec).expect("spec is JSON");
                let response = response(&spec);
                if response["kind"] == "err" {
                    for error in response["error"]["errors"].as_array().expect("invalid") {
                        let path = error["path"].as_str().expect("path is a string");
                        prop_assert!(sent.pointer(&pointer(path)).is_some_and(|at| *at != Value::Null), "{}", path);
                    }
                }
            }

            /// 型から書き出した JSON は、知らない項目を持たない。画面が書く URL が、断られることはない。
            #[test]
            fn 性質_任意の_spec_を書き出した_json_なら_知らない項目の誤りがない(spec in spec()) {
                let response = response(&spec);
                let errors = response["error"]["errors"].as_array().cloned().unwrap_or_default();
                for error in errors {
                    prop_assert_ne!(&error["violation"]["kind"], "unknownField", "{}", error);
                }
            }
        }
    }
}

#[cfg(test)]
mod dto_spec {
    mod json_にして戻すと元の値に等しい {
        use proptest::prelude::*;
        use slo_wasm::dto::Spec;

        use crate::property::spec;
        use crate::shared::config;

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_任意の_spec_なら_元の値と等しい(spec in spec()) {
                let json = serde_json::to_string(&spec).expect("spec is JSON");
                prop_assert_eq!(serde_json::from_str::<Spec>(&json).expect("same shape"), spec);
            }
        }
    }

    mod default_web_spec_は既定の_web_を_parse_spec_の応答の形で返す {
        use std::fs;
        use std::path::Path;

        #[test]
        fn 同値分割_引数なし_なら_fixtures_spec_default_web_の出力と同じバイト列() {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/spec");
            let fixture = fs::read_to_string(root.join("default-web/output.json"));
            let actual = format!("{}\n", slo_wasm::default_web_spec());
            assert_eq!(actual, fixture.expect("fixture is readable"));
        }
    }

    /// 書き間違えた項目を黙って捨てると、書いたつもりの値が使われない。場所つきで断る (ADR-0047)。
    mod 知らない項目を_場所つきですべて返す {
        use serde_json::{Value, json};

        use crate::defaults::{batch, web};

        fn errors(json: &Value) -> Value {
            let response: Value =
                serde_json::from_str(&slo_wasm::parse_spec(&json.to_string())).expect("JSON");
            assert_eq!(response["error"]["kind"], "invalid", "{response}");
            response["error"]["errors"].clone()
        }

        fn unknown(path: &str) -> Value {
            json!({ "path": path, "violation": { "kind": "unknownField" } })
        }

        fn web_json() -> Value {
            serde_json::to_value(web()).expect("spec is JSON")
        }

        /// いちばん外、入れ子の中、種類で形が決まる項目の中、並びの要素の中。
        #[test]
        fn デシジョンテーブル_4か所に知らない項目を1つずつ書く_なら_それぞれの場所を返す() {
            for (pointer, path) in [
                ("", "colour"),
                ("/stage/pool", "stage.pool.colour"),
                (
                    "/stage/delivery/redelivery",
                    "stage.delivery.redelivery.colour",
                ),
                (
                    "/scenarios/2/faults/0/at",
                    "scenarios[2].faults[0].at.colour",
                ),
                ("/scenarios/1", "scenarios[1].colour"),
                ("/slos/0", "slos[0].colour"),
                ("/faults", "faults.colour"),
            ] {
                let mut spec = web_json();
                spec.pointer_mut(pointer).expect("場所がある")["colour"] = json!("red");
                assert_eq!(errors(&spec), json!([unknown(path)]), "{pointer}");
            }
        }

        /// 値が `null` でも、入れ子でも、知らない項目は知らない項目である。中身は見ない。
        #[test]
        fn デシジョンテーブル_知らない項目の値が_null_と入れ子の_object_なら_どちらもその項目の場所だけを返す()
         {
            for value in [
                json!(null),
                json!({ "deep": { "deeper": 1 } }),
                json!([1, 2]),
            ] {
                let mut spec = web_json();
                spec["stage"]["colour"] = value.clone();
                assert_eq!(errors(&spec), json!([unknown("stage.colour")]), "{value}");
            }
        }

        /// 種類が決まると、持てる項目も決まる。ack を先に返す構成に、書き込む時点は書けない。
        #[test]
        fn 同値分割_ack_を先に返す構成に_effect_at_を書く_なら_その場所を返す() {
            let mut spec = web_json();
            spec["stage"]["delivery"]["ack"] = json!({ "kind": "beforeEffect", "effect_at": 0.8 });
            assert_eq!(
                errors(&spec),
                json!([unknown("stage.delivery.ack.effect_at")])
            );
        }

        /// 項目の名前の順に並べ、検証の誤りの前に置く。検証の誤りも、隠さずに返す。
        #[test]
        fn 同値分割_知らない項目が3つと範囲の外の値が1つ_なら_知らない項目を名前の順に並べてから検証の誤りを返す()
         {
            let mut spec = web_json();
            spec["zebra"] = json!(1);
            spec["apple"] = json!(1);
            spec["stage"]["pool"]["replica"] = json!(7);
            spec["stage"]["pool"]["replicas"] = json!(-1);
            assert_eq!(
                errors(&spec),
                json!([
                    unknown("apple"),
                    unknown("stage.pool.replica"),
                    unknown("zebra"),
                    {
                        "path": "stage.pool.replicas",
                        "violation": { "kind": "outOfRange", "expected": "count" },
                    },
                ])
            );
        }

        /// 障害の頻度は、書かなくてもよい項目である。`null` と書いても、知らない項目にはしない。中の知らない項目は断る。
        #[test]
        fn デシジョンテーブル_頻度に_null_と書く_頻度の中に知らない項目を書く_なら_受け入れと場所つきの誤り()
         {
            let mut null = web_json();
            null["faults_per_year"] = json!(null);
            let response: Value =
                serde_json::from_str(&slo_wasm::parse_spec(&null.to_string())).expect("JSON");
            assert_eq!(response["kind"], "ok");
            let mut inside = web_json();
            inside["faults_per_year"] =
                json!({ "processor_crashes": 1.0, "store_failures": 1.0, "per": "year" });
            assert_eq!(errors(&inside), json!([unknown("faults_per_year.per")]));
        }

        /// 書かなくてもよい項目の名前に、数字を付けた項目。添字を除くときに、名前の数字まで除くと、知っている項目に見える (ADR-0059)。
        #[test]
        fn デシジョンテーブル_書かなくてよい項目の名前に数字を付ける_なら_知らない項目として場所を返す()
         {
            let mut json = web_json();
            json["peak_share2"] = json!(0.5);
            json["faults_per_year9"] = json!({ "processor_crashes": 1.0, "store_failures": 1.0 });
            json["slos"][0]["on_time1"] = json!(0.5);
            assert_eq!(
                errors(&json),
                json!([
                    unknown("faults_per_year9"),
                    unknown("peak_share2"),
                    unknown("slos[0].on_time1"),
                ])
            );
        }

        /// 期限までに終わる割合の目標は、Completion の SLO だけが読む。ほかの SLO に書いた値は、読まれない。
        /// `null` は、書かなかったのと同じなので、受け入れる。
        #[test]
        fn デシジョンテーブル_availability_と_latency_の_slo_に_on_time_を書く_なら_null_だけ受け入れて値は知らない項目()
         {
            let mut null = web_json();
            null["slos"][0]["on_time"] = json!(null);
            null["slos"][1]["on_time"] = json!(null);
            let response: Value =
                serde_json::from_str(&slo_wasm::parse_spec(&null.to_string())).expect("JSON");
            assert_eq!(response["kind"], "ok");
            let mut written = web_json();
            written["slos"][0]["on_time"] = json!(0.5);
            written["slos"][1]["on_time"] = json!("garbage");
            assert_eq!(
                errors(&written),
                json!([unknown("slos[0].on_time"), unknown("slos[1].on_time")])
            );
        }

        /// 読めてしまうが、書いたとおりには読んでいない入力。オブジェクトの代わりに並びを書く。種類の名前の代わりに番号を書く。
        /// 中の知らない項目も調べられないので、形が違うと断る (ADR-0059)。
        #[test]
        fn デシジョンテーブル_オブジェクトの代わりに並び_種類の名前の代わりに番号_なら_wrong_shape()
        {
            let mut bounds = web_json();
            bounds["faults"] = json!([1, 0]);
            let mut time = web_json();
            time["scenarios"][1]["faults"][0]["at"] = json!(["at", 60.0]);
            let mut tag = web_json();
            tag["stage"]["store"]["nodes"]["replication"] = json!({ "kind": 0 });
            for (label, json) in [("上限", bounds), ("時刻", time), ("種類", tag)] {
                let response: Value =
                    serde_json::from_str(&slo_wasm::parse_spec(&json.to_string())).expect("JSON");
                assert_eq!(
                    response,
                    json!({ "kind": "err", "error": { "kind": "wrongShape" } }),
                    "{label}"
                );
            }
        }

        #[test]
        fn 同値分割_既定の_web_と_batch_なら_知らない項目はない() {
            for spec in [web(), batch()] {
                let json = serde_json::to_string(&spec).expect("spec is JSON");
                let response: Value =
                    serde_json::from_str(&slo_wasm::parse_spec(&json)).expect("JSON");
                assert_eq!(response["kind"], "ok");
            }
        }
    }

    /// 頻度を書かない構成は、項目を書き出さない。項目を足す前の URL と、同じ JSON になる。
    mod 障害の頻度は_書いた構成だけが_json_に持つ {
        use serde_json::{Value, json};

        use crate::defaults::web;

        fn response(json: &Value) -> Value {
            serde_json::from_str(&slo_wasm::parse_spec(&json.to_string())).expect("JSON")
        }

        #[test]
        fn デシジョンテーブル_頻度を書かない_null_と書く_なら_どちらも応答に項目がない() {
            let without = serde_json::to_value(web()).expect("spec is JSON");
            assert_eq!(without.get("faults_per_year"), None);
            let mut null = without.clone();
            null["faults_per_year"] = Value::Null;
            for given in [&without, &null] {
                let response = response(given);
                assert_eq!(response["kind"], "ok");
                assert_eq!(response["value"], without);
            }
        }

        #[test]
        fn 同値分割_停止を年に12回_store_の障害を年に0_5回と書く_なら_応答に同じ値がある() {
            let mut given = serde_json::to_value(web()).expect("spec is JSON");
            given["faults_per_year"] = json!({ "processor_crashes": 12.0, "store_failures": 0.5 });
            let response = response(&given);
            assert_eq!(response["kind"], "ok");
            assert_eq!(response["value"], given);
        }

        /// ピークが占める時間の割合も、書いた構成だけが持つ (ADR-0049)。
        #[test]
        fn デシジョンテーブル_割合を書かない_null_と書く_0_1と書く_百分率の10と書く_なら_項目なしと項目なしと同じ値と範囲の外()
         {
            let without = serde_json::to_value(web()).expect("spec is JSON");
            let with = |share: Value| {
                let mut given = without.clone();
                given["peak_share"] = share;
                given
            };
            assert_eq!(response(&with(Value::Null))["value"], without);
            assert_eq!(response(&with(json!(0.1)))["value"], with(json!(0.1)));
            assert_eq!(
                response(&with(json!(10.0)))["error"]["errors"],
                json!([{
                    "path": "peak_share",
                    "violation": { "kind": "outOfRange", "expected": "ratio" },
                }])
            );
        }

        #[test]
        fn デシジョンテーブル_負の頻度と100万を超える頻度_なら_それぞれの場所で_per_year_の範囲の外()
         {
            let mut given = serde_json::to_value(web()).expect("spec is JSON");
            given["faults_per_year"] =
                json!({ "processor_crashes": -1.0, "store_failures": 2_000_000.0 });
            let out_of_range = json!({ "kind": "outOfRange", "expected": "perYear" });
            assert_eq!(
                response(&given)["error"]["errors"],
                json!([
                    { "path": "faults_per_year.processor_crashes", "violation": out_of_range },
                    { "path": "faults_per_year.store_failures", "violation": out_of_range },
                ])
            );
        }
    }

    mod テンプレートの既定の構成と_fixtures_が一致する {
        use std::path::Path;
        use std::{env, fs};

        use crate::defaults::{batch, batch_with_frequencies, web};

        /// 既定の Web に、障害の頻度を書いた構成。App の停止は年に 12 回、DB の障害は年に 2 回。
        fn web_with_frequencies() -> slo_wasm::dto::Spec {
            slo_wasm::dto::Spec {
                faults_per_year: Some(slo_wasm::dto::FaultsPerYear {
                    processor_crashes: 12.0,
                    store_failures: 2.0,
                }),
                ..web()
            }
        }

        /// `web_with_frequencies` に、ピークが時間の 1 割を占めると書いた構成。
        fn web_with_peak_share() -> slo_wasm::dto::Spec {
            slo_wasm::dto::Spec {
                peak_share: Some(0.1),
                ..web_with_frequencies()
            }
        }

        /// `make fixtures-write` は、環境変数 `WRITE_FIXTURES` を付けてこのテストを走らせる。
        #[test]
        fn デシジョンテーブル_web_と_batch_の既定と頻度を書いた_web_なら_入力はその_spec_で出力はその_ok()
         {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/spec");
            for (name, spec) in [
                ("default-web", web()),
                ("default-batch", batch()),
                ("web-with-frequencies", web_with_frequencies()),
                ("batch-with-frequencies", batch_with_frequencies()),
                ("web-with-peak-share", web_with_peak_share()),
            ] {
                let input = serde_json::to_string_pretty(&spec).expect("spec is JSON");
                let value = serde_json::to_string(&spec).expect("spec is JSON");
                let output = format!(r#"{{"kind":"ok","value":{value}}}"#);
                for (file, text) in [("input.json", input), ("output.json", output)] {
                    let path = root.join(name).join(file);
                    let text = format!("{text}\n");
                    if env::var_os("WRITE_FIXTURES").is_some() {
                        fs::create_dir_all(root.join(name)).expect("fixtures is writable");
                        fs::write(&path, &text).expect("fixtures is writable");
                    }
                    let fixture = fs::read_to_string(&path).expect("fixture is readable");
                    assert_eq!(
                        text, fixture,
                        "{name}/{file} がテンプレートと違う。make fixtures-write で書き直す"
                    );
                }
            }
        }
    }
}
