#[cfg(test)]
mod defaults {
    use slo_model::{Attempts, Count, Rate, Ratio, Replication, Seconds, StoreNodes};
    use slo_template::{BatchInput, Records, WebInput, batch as batch_spec, web as web_spec};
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

    fn ratio(value: f64) -> Ratio {
        Ratio::try_new(value).unwrap()
    }

    /// 構想メモの Web の例。App 3 台、DB は同期複製。
    pub fn web() -> Spec {
        let spec = web_spec(WebInput {
            normal_traffic: rate(200.0),
            peak_traffic: rate(450.0),
            app_replicas: count(3),
            app_concurrency: count(4),
            mean_processing_time: seconds(0.02),
            client_timeout: seconds(1.0),
            max_attempts: Attempts::try_new(2).unwrap(),
            db: StoreNodes::Standby {
                replication: Replication::Sync,
                failover: seconds(30.0),
            },
            idempotent_write: true,
            availability_objective: ratio(0.9995),
            availability_window: seconds(2_592_000.0),
            latency_threshold: seconds(0.3),
            latency_objective: ratio(0.99),
        });
        Spec::from(&spec.expect("規則を満たす"))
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
        });
        Spec::from(&spec.expect("規則を満たす"))
    }
}

#[cfg(test)]
mod property {
    use proptest::collection::vec;
    use proptest::prelude::*;
    use proptest::test_runner::RngSeed;
    use slo_wasm::dto::{
        AckOrder, Delivery, Fault, FaultBounds, FaultTime, Load, Number, Pool, Redelivery,
        Replication, Scenario, ServiceTime, Slo, Spec, Stage, Store, StoreNodes, TimedFault,
        Workload,
    };

    /// 環境変数 `PROPTEST_RNG_SEED` と `PROPTEST_CASES` は、この設定より優先される。
    pub fn config() -> ProptestConfig {
        ProptestConfig {
            rng_seed: RngSeed::Fixed(20_261_225),
            failure_persistence: None,
            ..ProptestConfig::default()
        }
    }

    /// 規則を満たさない値も含む、JSON で書ける任意の `Spec`。
    pub fn spec() -> impl Strategy<Value = Spec> {
        let faults =
            (number(), number()).prop_map(|(processor_crashes, store_failures)| FaultBounds {
                processor_crashes,
                store_failures,
            });
        (
            stage(),
            workload(),
            vec(slo(), 0..4),
            faults,
            vec(scenario(), 0..4),
        )
            .prop_map(|(stage, workload, slos, faults, scenarios)| Spec {
                stage,
                workload,
                slos,
                faults,
                scenarios,
            })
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
            any::<f64>().prop_map(|deadline| Slo::Completion { deadline }),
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
            assert_eq!(
                response(&json!(3.0)),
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
        use crate::property::{config, spec};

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
        }
    }
}

#[cfg(test)]
mod dto_spec {
    mod json_にして戻すと元の値に等しい {
        use proptest::prelude::*;
        use slo_wasm::dto::Spec;

        use crate::property::{config, spec};

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_任意の_spec_なら_元の値と等しい(spec in spec()) {
                let json = serde_json::to_string(&spec).expect("spec is JSON");
                prop_assert_eq!(serde_json::from_str::<Spec>(&json).expect("same shape"), spec);
            }
        }
    }

    mod テンプレートの既定の構成と_fixtures_が一致する {
        use std::path::Path;
        use std::{env, fs};

        use crate::defaults::{batch, web};

        /// `make fixtures-write` は、環境変数 `WRITE_FIXTURES` を付けてこのテストを走らせる。
        #[test]
        fn デシジョンテーブル_web_と_batch_の既定_なら_入力はその_spec_で出力はその_ok() {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/spec");
            for (name, spec) in [("default-web", web()), ("default-batch", batch())] {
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
