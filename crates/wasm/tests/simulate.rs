#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod shared;

#[cfg(test)]
mod setup {
    use serde_json::Value;
    use slo_wasm::dto::{
        Number, Redelivery, Replication, ServiceTime, SimulateRequest, Spec, StoreNodes, Workload,
    };

    use crate::fixtures::spec;

    /// 既定の Web の 2 つ目の場面。毎秒 200 件で、60 秒に App が 1 台止まる。
    pub fn crashed_web() -> Spec {
        only_scenario(spec("default-web"), 1)
    }

    /// 既定の Web の 3 つ目の場面を、1 台の Store で走らせる。毎秒 200 件で、60 秒に Store が失われる。
    pub fn single_store() -> Spec {
        let mut spec = only_scenario(spec("default-web"), 2);
        spec.stage.store.nodes = StoreNodes::Single;
        spec
    }

    /// 処理能力は毎秒 5 件で、通常の負荷はその 7 割、ピークは 9 割。待ち行列、timeout、重複、欠損がどれも起きる。
    pub fn crowded_web() -> Spec {
        let mut spec = spec("default-web");
        spec.workload = Workload::Open {
            normal: 3.5,
            peak: 4.5,
        };
        spec.stage.delivery.redelivery = Redelivery::ClientRetry { timeout: 10.0 };
        spec.stage.pool.concurrency = Number::Integer(1);
        spec.stage.pool.service = ServiceTime::Exponential { mean: 0.6 };
        spec.stage.store.nodes = StoreNodes::Standby {
            replication: Replication::Async { lag: 2.0 },
            failover: 10.0,
        };
        spec.stage.store.idempotent_effect = false;
        spec
    }

    pub fn exponential_batch() -> Spec {
        let mut spec = spec("default-batch");
        spec.stage.pool.service = ServiceTime::Exponential { mean: 30.0 };
        spec
    }

    /// 完了の時刻が、乱数から作った処理時間そのものになる。
    pub fn one_item_batch() -> Spec {
        let mut spec = only_scenario(exponential_batch(), 0);
        spec.workload = Workload::Backlog {
            items: Number::Integer(1),
            start: 0.0,
        };
        spec.stage.pool.service = ServiceTime::Exponential { mean: 1.0 };
        spec
    }

    /// 構想メモの Web の構成。既定の Web の App を 3 台にする。処理能力は毎秒 450 件で、通常は 200 件、ピークは 450 件。
    /// `docs/design.md` の表の数字は、この構成のものである (ADR-0050)。
    pub fn memo_web() -> Spec {
        let mut spec = spec("default-web");
        spec.stage.pool.replicas = Number::Integer(3);
        spec.workload = Workload::Open {
            normal: 200.0,
            peak: 450.0,
        };
        spec
    }

    /// `memo_web` の、毎秒 200 件で 60 秒に DB の障害が起きる場面だけ。`max_attempts` 回まで届ける。
    pub fn memo_failover(max_attempts: u32) -> Spec {
        let mut spec = only_scenario(memo_web(), 2);
        spec.stage.delivery.max_attempts = Number::Integer(max_attempts);
        spec
    }

    /// 敵対レビューの系統 6 の構成。毎秒 500 件が届き、App は始めから 1 台止まっていて、client は 100 ms で timeout する。
    /// 処理能力は毎秒 300 件で、足りない。
    pub fn overloaded_short_timeout() -> Spec {
        let mut spec = only_scenario(memo_web(), 1);
        spec.workload = Workload::Open {
            normal: 500.0,
            peak: 500.0,
        };
        spec.stage.delivery.redelivery = Redelivery::ClientRetry { timeout: 0.1 };
        if let Some(fault) = spec
            .scenarios
            .iter_mut()
            .flat_map(|scenario| &mut scenario.faults)
            .next()
        {
            fault.at = slo_wasm::dto::FaultTime::At { time: 0.0 };
        }
        spec
    }

    /// 既定の batch から、checkpoint を外した構成。Worker 1 台の担当分が、1 つの Item になる。
    /// `fixtures/spec/batch-with-frequencies` から、見積もりの項目を除いたものである。
    pub fn batch_without_checkpoint() -> Spec {
        let mut spec = spec("batch-with-frequencies");
        spec.faults_per_year = None;
        for slo in &mut spec.slos {
            if let slo_wasm::dto::Slo::Completion { on_time, .. } = slo {
                *on_time = None;
            }
        }
        spec
    }

    /// 既定の batch で、Storage への書き込みを冪等にしない構成。
    pub fn batch_not_idempotent() -> Spec {
        let mut spec = spec("default-batch");
        spec.stage.store.idempotent_effect = false;
        spec
    }

    /// checkpoint のない batch で、書き込みの前に ack を返す構成。
    pub fn batch_ack_first() -> Spec {
        let mut spec = batch_without_checkpoint();
        spec.stage.delivery.ack = slo_wasm::dto::AckOrder::BeforeEffect;
        spec
    }

    pub fn only_scenario(mut spec: Spec, index: usize) -> Spec {
        spec.scenarios = vec![spec.scenarios.swap_remove(index)];
        spec
    }

    pub fn request(spec: Spec, seed: u32) -> String {
        serde_json::to_string_pretty(&SimulateRequest { spec, seed }).expect("request is JSON")
    }

    /// `ok` の応答の `value`。
    pub fn simulated(spec: Spec, seed: u32) -> Value {
        let response = slo_wasm::simulate(&request(spec, seed));
        let mut response: Value = serde_json::from_str(&response).expect("response is JSON");
        assert_eq!(response["kind"], "ok", "{response}");
        response["value"].take()
    }
}

#[cfg(test)]
mod simulate {
    /// `output.json` は `simulate` に作らせた応答で、変化に気づくためにある。要求ではない。
    /// 同じ入力を実物の Wasm に渡す `web/src/engine/simulate.test.ts` と、バイト列を揃える役目もある。
    mod 入力と応答が_fixtures_と一致する {
        use slo_wasm::dto::Spec;

        use crate::fixtures::{assert_fixture, spec};
        use crate::setup::{
            batch_ack_first, batch_not_idempotent, batch_without_checkpoint, crowded_web,
            exponential_batch, memo_failover, one_item_batch, overloaded_short_timeout, request,
            single_store,
        };

        fn assert_pinned(name: &str, spec: Spec, seed: u32) {
            let input = request(spec, seed);
            assert_fixture(&format!("sim/{name}/input.json"), &input);
            assert_fixture(
                &format!("sim/{name}/output.json"),
                &slo_wasm::simulate(&input),
            );
        }

        #[test]
        fn 同値分割_既定の_web_の6場面_なら_同じバイト列() {
            assert_pinned("default-web", spec("default-web"), 1);
        }

        #[test]
        fn 同値分割_既定の_batch_と停止の_sweep_なら_同じバイト列() {
            assert_pinned("default-batch", spec("default-batch"), 2);
        }

        #[test]
        fn 同値分割_指数分布の処理時間で混む_web_の6場面_なら_同じバイト列() {
            assert_pinned("crowded-web", crowded_web(), 3);
        }

        #[test]
        fn 境界値_seedがu32の最大値で処理時間が指数分布の_batch_なら_同じバイト列() {
            assert_pinned("exponential-batch", exponential_batch(), u32::MAX);
        }

        #[test]
        fn 同値分割_1台の_store_の障害_なら_同じバイト列() {
            assert_pinned("single-store-failure", single_store(), 5);
        }

        /// `docs/design.md` の「Availability SLO の答え方」の表の、DB failover の行。損失と回復の秒数は seed で変わるので、5 つの seed を固定する。
        #[test]
        fn デシジョンテーブル_構想メモの_web_の_db_failover_を_seed_1から5_なら_同じバイト列() {
            for seed in 1..=5 {
                assert_pinned(
                    &format!("memo-web-failover-seed-{seed}"),
                    memo_failover(2),
                    seed,
                );
            }
        }

        /// 同じ表の、retry なしの行と、retry 3 回の行。
        #[test]
        fn デシジョンテーブル_構想メモの_web_の_db_failover_で_retry_なしと3回_なら_同じバイト列() {
            assert_pinned("memo-web-failover-no-retry", memo_failover(1), 1);
            assert_pinned("memo-web-failover-retry-3", memo_failover(3), 1);
        }

        /// 敵対レビューの系統 6。成功した件数と、300 ms 以内に成功した件数が等しい。
        #[test]
        fn 同値分割_timeout_100ミリ秒の過負荷_なら_同じバイト列() {
            assert_pinned("overloaded-short-timeout", overloaded_short_timeout(), 1);
        }

        /// `docs/design.md` の batch の表の、2 行目から 4 行目。1 行目は `default-batch` にある。
        #[test]
        fn デシジョンテーブル_checkpoint_なしと冪等なしと_ack_が先の_batch_なら_同じバイト列() {
            assert_pinned("batch-without-checkpoint", batch_without_checkpoint(), 2);
            assert_pinned("batch-not-idempotent", batch_not_idempotent(), 2);
            assert_pinned("batch-ack-first", batch_ack_first(), 2);
        }

        /// 対数の値が最後の桁だけ違っても、ほかの fixture の応答は変わらない。時計に足すときに丸められる。
        #[test]
        fn 同値分割_1件の_batch_をseed_0から99_なら_処理時間の最後の桁まで同じバイト列() {
            let spec = serde_json::to_string_pretty(&one_item_batch()).expect("spec is JSON");
            let outputs: Vec<_> = (0..100)
                .map(|seed| slo_wasm::simulate(&request(one_item_batch(), seed)))
                .collect();
            assert_fixture("sim/one-item-batch/spec.json", &spec);
            assert_fixture(
                "sim/one-item-batch/outputs.json",
                &format!("[{}]", outputs.join(",\n")),
            );
        }
    }

    mod 設計と構想メモの数字を応答に書く {
        use serde_json::json;

        use crate::fixtures::spec;
        use crate::setup::{crashed_web, only_scenario, simulated, single_store};

        /// 3 時間 35 分は `docs/concept.md` の「推定処理時間」。30 分の固定の時間を含む。
        /// 1 台の担当分は 333,333 件で、333 個の Item に分ける。3 台で 999 個。333 周で終わり、全量を毎秒 30 件 × 3 台で処理した長さになる。
        /// 1,800 秒に始まり、11,111.11 秒かかって、12,911.11 秒に終わる (ADR-0058)。
        #[test]
        fn 同値分割_既定の_batch_で障害なし_なら_3時間35分に全itemが成功() {
            let batch = only_scenario(spec("default-batch"), 0);
            let results = simulated(batch, 1);
            assert_eq!(results[0]["counts"]["succeeded"], 999);
            let completion = &results[0]["completion"];
            assert_eq!(completion["kind"], "at");
            let time = completion["time"].as_f64().expect("time is a number");
            assert!((time - 12_911.111).abs() < 0.001, "{time}");
        }

        /// `docs/design.md` の「Availability SLO の答え方」の、App 1 台停止の行。損失は 0。
        #[test]
        fn 同値分割_毎秒200件でappが1台停止_なら_1件も失わずすぐ回復() {
            let results = simulated(crashed_web(), 1);
            let counts = &results[0]["counts"];
            assert!(counts["arrivals"].as_u64() > Some(0));
            assert_eq!(counts["succeeded"], counts["arrivals"]);
            assert_eq!(
                (&counts["gave_up"], &counts["lost"]),
                (&json!(0), &json!(0))
            );
            assert_eq!(
                results[0]["incident"],
                json!({
                    "baseline_failures": 0,
                    "recovery": { "kind": "recovered", "after": 0.0, "extra_failures": 0 },
                })
            );
        }

        /// 失われた node は戻らない (`docs/design.md` の「敵対レビューで直したこと」の系統 1)。
        /// 600 秒は、同じ文書の「Availability SLO の答え方」が「回復しない」と答えるまでに観測した長さ。
        #[test]
        fn 同値分割_1台の_store_が失われる_なら_600秒たっても回復せず成功した全itemが欠損() {
            let results = simulated(single_store(), 1);
            assert_eq!(results[0]["observed_seconds"], 600);
            assert_eq!(
                results[0]["incident"]["recovery"],
                json!({ "kind": "doesNotRecover" })
            );
            let counts = &results[0]["counts"];
            assert!(counts["succeeded"].as_u64() > Some(0));
            assert_eq!(counts["lost"], counts["succeeded"]);
        }
    }

    mod 結果は_spec_の_scenarios_と同じ順に並ぶ {
        use serde_json::Value;

        use crate::setup::{crowded_web, simulated};

        #[test]
        fn 同値分割_停止と障害なしの2場面_なら_先頭にだけ障害の結果がある() {
            let mut spec = crowded_web();
            spec.scenarios.truncate(2);
            spec.scenarios.reverse();
            let results = simulated(spec, 1);
            assert_eq!(results.as_array().map(Vec::len), Some(2));
            assert_ne!(results[0]["incident"], Value::Null);
            assert_eq!(results[1]["incident"], Value::Null);
        }
    }

    mod seed_だけで乱数の列が決まる {
        use crate::setup::{crowded_web, only_scenario, simulated};

        #[test]
        fn 同値分割_同じseedと違うseed_なら_同じ結果と違う結果() {
            let run = |seed| simulated(only_scenario(crowded_web(), 0), seed);
            assert_eq!(run(1), run(1));
            assert_ne!(run(1), run(2));
        }
    }

    mod 読めない入力と検証で断る入力には_parse_spec_と同じ誤りを返す {
        use crate::fixtures::read;

        #[test]
        fn デシジョンテーブル_fixtures_spec_の誤りの入力_なら_同じ場所の出力とバイト列が一致() {
            for name in [
                "invalid-json",
                "wrong-shape",
                "negative-count",
                "frequencies-out-of-range",
                "unknown-field",
                "three-errors",
            ] {
                let input = read(&format!("spec/{name}/input.json"));
                let request = format!(r#"{{"spec":{input},"seed":1}}"#);
                let actual = format!("{}\n", slo_wasm::simulate(&request));
                assert_eq!(actual, read(&format!("spec/{name}/output.json")), "{name}");
            }
        }
    }

    mod seed_は_u32_の整数だけを受け入れる {
        use serde_json::{Value, json};

        use crate::fixtures::spec;

        fn response(seed: &Value) -> Value {
            let request = json!({ "spec": spec("default-batch"), "seed": seed });
            serde_json::from_str(&slo_wasm::simulate(&request.to_string()))
                .expect("response is JSON")
        }

        #[test]
        fn 境界値_0とu32の最大値_なら_ok() {
            for seed in [0, u32::MAX] {
                assert_eq!(response(&json!(seed))["kind"], "ok", "{seed}");
            }
        }

        #[test]
        fn 境界値_負の数と最大値の1つ上と小数と_null_なら_wrong_shape() {
            for seed in [json!(-1), json!(4_294_967_296_u64), json!(0.5), json!(null)] {
                assert_eq!(
                    response(&seed),
                    json!({ "kind": "err", "error": { "kind": "wrongShape" } }),
                    "{seed}"
                );
            }
        }
    }
}

#[cfg(test)]
mod dto_simulated {
    mod simulator_の結果を取り違えずに写す {
        use serde_json::{Value, json};
        use slo_model::Seconds;
        use slo_sim::{Completion, Counts, Incident, Recovery, Simulated, Within};
        use slo_wasm::dto;

        fn seconds(value: f64) -> Seconds {
            Seconds::try_new(value).unwrap()
        }

        fn counts() -> (Counts, Value) {
            let counts = Counts {
                arrivals: 10,
                succeeded: 11,
                gave_up: 12,
                pending: 13,
                duplicates: 14,
                lost: 15,
                within: vec![
                    Within {
                        threshold: seconds(0.5),
                        succeeded: 16,
                    },
                    Within {
                        threshold: seconds(0.25),
                        succeeded: 17,
                    },
                ],
                live_timeouts: 18,
            };
            let json = json!({
                "arrivals": 10,
                "succeeded": 11,
                "gave_up": 12,
                "pending": 13,
                "duplicates": 14,
                "lost": 15,
                "within": [
                    { "threshold": 0.5, "succeeded": 16 },
                    { "threshold": 0.25, "succeeded": 17 },
                ],
                "live_timeouts": 18,
            });
            (counts, json)
        }

        fn copied(simulated: Simulated) -> Value {
            serde_json::to_value(dto::Simulated::from(simulated)).expect("result is JSON")
        }

        #[test]
        fn デシジョンテーブル_open_の障害なしと3通りの回復_なら_件数と_kind_が同じ_json() {
            let recovered = Recovery::Recovered {
                after: seconds(1.5),
                extra_failures: 21,
            };
            for (recovery, expected) in [
                (None, Value::Null),
                (
                    Some(recovered),
                    json!({ "kind": "recovered", "after": 1.5, "extra_failures": 21 }),
                ),
                (
                    Some(Recovery::DoesNotRecover),
                    json!({ "kind": "doesNotRecover" }),
                ),
                (Some(Recovery::CutShort), json!({ "kind": "cutShort" })),
                (
                    Some(Recovery::FaultNotReached),
                    json!({ "kind": "faultNotReached" }),
                ),
            ] {
                let (counts, counts_json) = counts();
                let incident = recovery.map(|recovery| Incident {
                    baseline_failures: 20,
                    recovery,
                });
                let incident_json = incident
                    .map(|_| json!({ "baseline_failures": 20, "recovery": expected }))
                    .unwrap_or_default();
                assert_eq!(
                    copied(Simulated::Open {
                        observed_seconds: 19,
                        counts,
                        incident,
                    }),
                    json!({
                        "kind": "open",
                        "observed_seconds": 19,
                        "counts": counts_json,
                        "incident": incident_json,
                    })
                );
            }
        }

        #[test]
        fn デシジョンテーブル_backlog_の3通りの完了_なら_件数と_kind_が同じ_json() {
            for (completion, expected) in [
                (
                    Completion::At(seconds(22.5)),
                    json!({ "kind": "at", "time": 22.5 }),
                ),
                (
                    Completion::AfterMaxSeconds,
                    json!({ "kind": "afterMaxSeconds" }),
                ),
                (Completion::Never, json!({ "kind": "never" })),
            ] {
                let (counts, counts_json) = counts();
                let worst_fault_times = vec![seconds(40.5), seconds(41.5)];
                assert_eq!(
                    copied(Simulated::Backlog {
                        counts,
                        completion,
                        worst_fault_times,
                        swept: vec![completion, Completion::Never],
                    }),
                    json!({
                        "kind": "backlog",
                        "counts": counts_json,
                        "completion": expected,
                        "worst_fault_times": [40.5, 41.5],
                        "swept": [expected, { "kind": "never" }],
                    })
                );
            }
        }
    }

    mod json_にして戻すと元の値に等しい {
        use proptest::collection::vec;
        use proptest::option;
        use proptest::prelude::*;
        use slo_wasm::dto::{
            Completion, Counts, Incident, Recovery, SimulateRequest, Simulated, Within,
        };

        use crate::fixtures::spec;
        use crate::shared::config;

        fn simulated() -> impl Strategy<Value = Simulated> {
            prop_oneof![
                (any::<u32>(), counts(), option::of(incident())).prop_map(
                    |(observed_seconds, counts, incident)| Simulated::Open {
                        observed_seconds,
                        counts,
                        incident,
                    }
                ),
                (
                    counts(),
                    completion(),
                    vec(any::<f64>(), 0..3),
                    vec(completion(), 0..3)
                )
                    .prop_map(|(counts, completion, worst_fault_times, swept)| {
                        Simulated::Backlog {
                            counts,
                            completion,
                            worst_fault_times,
                            swept,
                        }
                    }),
            ]
        }

        fn counts() -> impl Strategy<Value = Counts> {
            let within = any::<(f64, u32)>().prop_map(|(threshold, succeeded)| Within {
                threshold,
                succeeded,
            });
            (any::<[u32; 7]>(), vec(within, 0..4)).prop_map(
                |(
                    [
                        arrivals,
                        succeeded,
                        gave_up,
                        pending,
                        duplicates,
                        lost,
                        live_timeouts,
                    ],
                    within,
                )| Counts {
                    arrivals,
                    succeeded,
                    gave_up,
                    pending,
                    duplicates,
                    lost,
                    within,
                    live_timeouts,
                },
            )
        }

        fn incident() -> impl Strategy<Value = Incident> {
            let recovery = prop_oneof![
                any::<(f64, u32)>().prop_map(|(after, extra_failures)| Recovery::Recovered {
                    after,
                    extra_failures,
                }),
                Just(Recovery::DoesNotRecover),
                Just(Recovery::CutShort),
                Just(Recovery::FaultNotReached),
            ];
            (any::<u32>(), recovery).prop_map(|(baseline_failures, recovery)| Incident {
                baseline_failures,
                recovery,
            })
        }

        fn completion() -> impl Strategy<Value = Completion> {
            prop_oneof![
                any::<f64>().prop_map(|time| Completion::At { time }),
                Just(Completion::AfterMaxSeconds),
                Just(Completion::Never),
            ]
        }

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_任意の結果の列_なら_元の値と等しい(results in vec(simulated(), 0..4)) {
                let json = serde_json::to_string(&results).expect("results are JSON");
                prop_assert_eq!(serde_json::from_str::<Vec<Simulated>>(&json).expect("same shape"), results);
            }

            #[test]
            fn 性質_任意のseedの依頼_なら_元の値と等しい(seed in any::<u32>()) {
                let request = SimulateRequest { spec: spec("default-web"), seed };
                let json = serde_json::to_string(&request).expect("request is JSON");
                prop_assert_eq!(serde_json::from_str::<SimulateRequest>(&json).expect("same shape"), request);
            }
        }
    }
}
