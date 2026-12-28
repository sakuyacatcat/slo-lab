#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod shared;

#[cfg(test)]
mod setup {
    use serde_json::Value;
    use slo_wasm::dto::{AssessRequest, Spec};

    pub fn request(spec: Spec, seed: u32) -> String {
        serde_json::to_string_pretty(&AssessRequest { spec, seed }).expect("request is JSON")
    }

    /// `ok` の応答の `value`。
    pub fn findings(spec: Spec, seed: u32) -> Vec<Value> {
        let response = slo_wasm::assess(&request(spec, seed));
        let mut response: Value = serde_json::from_str(&response).expect("response is JSON");
        assert_eq!(response["kind"], "ok", "{response}");
        match response["value"].take() {
            Value::Array(findings) => findings,
            value => panic!("所見の列が返る: {value}"),
        }
    }
}

#[cfg(test)]
mod assess {
    /// `output.json` は `assess` に作らせた応答で、変化に気づくためにある。要求ではない。
    /// 同じ入力を実物の Wasm に渡す `web/src/engine/assess.test.ts` と、バイト列を揃える役目もある。
    mod 入力と応答が_fixtures_と一致する {
        use crate::fixtures::{assert_fixture, spec};
        use crate::setup::request;

        fn assert_pinned(name: &str, seed: u32) {
            let input = request(spec(name), seed);
            assert_fixture(&format!("assess/{name}/input.json"), &input);
            assert_fixture(
                &format!("assess/{name}/output.json"),
                &slo_wasm::assess(&input),
            );
        }

        #[test]
        fn 同値分割_既定の_web_なら_同じバイト列() {
            assert_pinned("default-web", 1);
        }

        #[test]
        fn 同値分割_既定の_batch_なら_同じバイト列() {
            assert_pinned("default-batch", 2);
        }

        /// App の停止が年に 12 回、DB の障害が年に 2 回。Availability の根拠に、負荷ごとの見積もりが並ぶ。
        #[test]
        fn 同値分割_障害の頻度を書いた_web_なら_同じバイト列() {
            assert_pinned("web-with-frequencies", 1);
        }

        /// 頻度を書いた Web に、ピークが時間の 1 割を占めると書いた構成。見積もりは、混ぜた 1 つになる。
        #[test]
        fn 同値分割_ピークの割合も書いた_web_なら_同じバイト列() {
            assert_pinned("web-with-peak-share", 1);
        }

        /// checkpoint のない batch に、99% の目標と、Worker の停止が年に 12 回という頻度を書いた構成。
        /// Completion の根拠に、1 回の実行が期限に間に合う確率の見積もりが並ぶ。
        #[test]
        fn 同値分割_目標と頻度を書いた_batch_なら_同じバイト列() {
            assert_pinned("batch-with-frequencies", 2);
        }
    }

    /// `docs/design.md` の表の数字を、fixture に固定する (ADR-0050)。表は、構想メモの Web の構成 (App 3 台) のものである。
    mod 設計の表の構成の入力と応答が_fixtures_と一致する {
        use slo_wasm::dto::{Number, Spec, Workload};

        use crate::fixtures::{assert_fixture, spec};
        use crate::setup::request;

        fn assert_pinned(name: &str, spec: Spec) {
            let input = request(spec, 1);
            assert_fixture(&format!("assess/{name}/input.json"), &input);
            assert_fixture(
                &format!("assess/{name}/output.json"),
                &slo_wasm::assess(&input),
            );
        }

        /// 構想メモの Web の構成。既定の Web の App を 3 台にする。処理能力は毎秒 450 件で、通常は 200 件、ピークは `peak` 件。
        fn memo_web(peak: f64, max_attempts: u32) -> Spec {
            let mut spec = spec("default-web");
            spec.stage.pool.replicas = Number::Integer(3);
            spec.stage.delivery.max_attempts = Number::Integer(max_attempts);
            spec.workload = Workload::Open {
                normal: 200.0,
                peak,
            };
            spec
        }

        /// 場面を `indices` の順に残す。既定の Web の場面は、通常とピークのそれぞれで、障害なし、App の停止、DB の障害。
        fn scenes(mut spec: Spec, indices: &[usize]) -> Spec {
            spec.scenarios = indices
                .iter()
                .map(|&index| spec.scenarios[index].clone())
                .collect();
            spec
        }

        /// 「Availability SLO の答え方」の表の、DB failover 30 秒と、App 1 台停止の行。処理能力の 300 req/s も、ここにある。
        #[test]
        fn 同値分割_構想メモの_web_の通常の3場面_なら_同じバイト列() {
            assert_pinned("memo-web", scenes(memo_web(450.0, 2), &[0, 1, 2]));
        }

        /// 同じ表の、retry なしの行と、retry 3 回の行。
        #[test]
        fn デシジョンテーブル_構想メモの_web_の_db_failover_で_retry_なしと3回_なら_同じバイト列() {
            assert_pinned("memo-web-no-retry", scenes(memo_web(450.0, 1), &[2]));
            assert_pinned("memo-web-retry-3", scenes(memo_web(450.0, 3), &[2]));
        }

        /// 「敵対レビューで直したこと」の系統 2。再配信までの時間 (120 秒) が、処理時間より短い batch。
        /// 検査器は「完了できる」と言い、シミュレーターは仮定が破れたことを数え、Completion は満たさない。
        #[test]
        fn 同値分割_処理時間より短い_visibility_timeout_の_batch_なら_同じバイト列() {
            use slo_wasm::dto::{Redelivery, Slo};

            let mut spec = scenes(spec("batch-with-frequencies"), &[0]);
            spec.faults_per_year = None;
            for slo in &mut spec.slos {
                if let Slo::Completion { on_time, .. } = slo {
                    *on_time = None;
                }
            }
            spec.workload = Workload::Backlog {
                items: Number::Integer(2),
                start: 1_800.0,
            };
            spec.stage.pool.replicas = Number::Integer(2);
            spec.stage.pool.concurrency = Number::Integer(2);
            spec.stage.delivery.max_attempts = Number::Integer(2);
            spec.stage.delivery.redelivery = Redelivery::Visibility { timeout: 120.0 };
            assert_pinned("short-visibility-timeout", spec);
        }

        /// 240 秒の観測では失敗が見えない構成を、待ち行列の式が「満たさない」と答える (ADR-0052)。理由は 4 通りある。
        /// どれも、障害のない場面が 1 つで、処理時間は指数分布である。
        fn queue(replicas: u32, mean: f64, rate: f64, timeout: f64, attempts: u32) -> Spec {
            use slo_wasm::dto::{Redelivery, ServiceTime};

            let mut spec = scenes(spec("default-web"), &[0]);
            spec.stage.pool.replicas = Number::Integer(replicas);
            spec.stage.pool.concurrency = Number::Integer(1);
            spec.stage.pool.service = ServiceTime::Exponential { mean };
            spec.stage.delivery.max_attempts = Number::Integer(attempts);
            spec.stage.delivery.redelivery = Redelivery::ClientRetry { timeout };
            spec.workload = Workload::Open {
                normal: rate,
                peak: rate,
            };
            spec.faults.processor_crashes = Number::Integer(0);
            spec
        }

        /// 3 台が 1 件を平均 1 秒で処理し、毎秒 2.955 件が届く。再送はしない。client は 60 秒待つ。
        /// 目標は、99% が成功することと、95% が 30 秒以内に成功すること。240 秒の観測では、1 件も失敗しない。
        /// Availability は「timeout までに終わらない割合」、Latency は「閾値以内に成功する割合の上限」で答える。
        #[test]
        fn 同値分割_利用率が_98_5_パーセントで再送のない構成_なら_同じバイト列() {
            use slo_wasm::dto::Slo;

            let mut spec = queue(3, 1.0, 2.955, 60.0, 1);
            spec.slos = vec![
                Slo::Availability {
                    objective: 0.99,
                    window: 2_592_000.0,
                },
                Slo::Latency {
                    threshold: 30.0,
                    objective: 0.95,
                },
            ];
            assert_pinned("near-saturation", spec);
        }

        /// 10 台が 1 件を平均 0.02 秒で処理し、毎秒 495 件が届く。2 回まで送る。全部が再送されると、毎秒 990 件で、処理能力の 500 件を超える。
        /// seed 1 の 240 秒の観測では、1 件も失敗しない。「待ち時間がいちど timeout を超えると、回復しない」で答える。
        #[test]
        fn 同値分割_再送が処理能力を超える構成_なら_同じバイト列() {
            assert_pinned("retries-over-capacity", queue(10, 0.02, 495.0, 1.0, 2));
        }

        /// 15 台が毎秒 750 件を処理し、毎秒 800 件が届く。client は 30 秒待つので、240 秒の観測では、1 件も失敗しない。
        /// 「負荷が処理能力以上」で答える。処理能力の所見も、満たさない。
        #[test]
        fn 同値分割_負荷が処理能力を超えて_client_が長く待つ構成_なら_同じバイト列() {
            assert_pinned(
                "overloaded-patient-clients",
                queue(15, 0.02, 800.0, 30.0, 2),
            );
        }

        /// 処理時間が固定で、利用率が 98.5% の構成。3 台が 1 件をちょうど 1 秒で処理し、毎秒 2.955 件が届く。再送はしない。client は 60 秒待つ。
        /// 目標は、99.9% が成功することと、95% が 30 秒以内に成功すること。240 秒の観測では、1 件も失敗しない。
        /// 失敗の割合の下限 (約 0.43%) と、閾値以内に成功する割合の上限 (約 93.5%) で答える (ADR-0061)。
        #[test]
        fn 同値分割_処理時間が固定で利用率が_98_5_パーセントの構成_なら_同じバイト列() {
            use slo_wasm::dto::{ServiceTime, Slo};

            let mut spec = queue(3, 1.0, 2.955, 60.0, 1);
            spec.stage.pool.service = ServiceTime::Fixed { time: 1.0 };
            spec.slos = vec![
                Slo::Availability {
                    objective: 0.999,
                    window: 2_592_000.0,
                },
                Slo::Latency {
                    threshold: 30.0,
                    objective: 0.95,
                },
            ];
            assert_pinned("fixed-near-saturation", spec);
        }

        /// checkpoint のない batch を 4 台で走らせ、停止の `Sweep` を 2 つ重ねる。1 件は 8,333 秒で、期限は、始めから 1 件の 2.5 倍あと。
        /// 2 つの停止が、どちらも障害のない実行のあいだに起きると、遅くても 1 件の 2.1 倍で終わる。
        /// 2 つ目が、やり直しの最中に起きると、3.2 倍かかり、期限を過ぎる。延びた分の時刻も試す (ADR-0060)。
        #[test]
        fn 同値分割_停止の_sweep_を2つ重ねた_batch_なら_同じバイト列() {
            use slo_wasm::dto::{
                Fault, FaultTime, Load, Redelivery, Scenario, ServiceTime, Slo, TimedFault,
            };

            let item = 1_000_000.0 / 4.0 / 30.0;
            let mut spec = spec("batch-with-frequencies");
            spec.faults_per_year = None;
            spec.stage.pool.replicas = Number::Integer(4);
            spec.stage.pool.service = ServiceTime::Fixed { time: item };
            spec.stage.delivery.redelivery = Redelivery::Visibility {
                timeout: 1.1 * item,
            };
            spec.workload = Workload::Backlog {
                items: Number::Integer(4),
                start: 1_800.0,
            };
            spec.faults.processor_crashes = Number::Integer(2);
            spec.slos = vec![Slo::Completion {
                deadline: 1_800.0 + 2.5 * item,
                on_time: None,
            }];
            let sweep = || TimedFault {
                fault: Fault::ProcessorCrash,
                at: FaultTime::Sweep {
                    points: Number::Integer(8),
                },
            };
            spec.scenarios = vec![
                Scenario {
                    load: Load::Backlog,
                    faults: Vec::new(),
                },
                Scenario {
                    load: Load::Backlog,
                    faults: vec![sweep(), sweep()],
                },
            ];
            assert_pinned("batch-two-sweeps", spec);
        }

        /// 2 回目の敵対レビューで見つかった、batch の誤った「満たす」。どちらも、いまは満たさない。
        /// 既定の batch で、期限を 05:05 にする。checkpoint があるので、始めに止まるといちばん遅く、05:08 に終わる (ADR-0054)。
        /// 実行の真ん中あたりだけを試していたときは、最悪が 05:02 で、「満たす」だった。
        #[test]
        fn 同値分割_既定の_batch_で期限が_05_05_なら_同じバイト列() {
            use slo_wasm::dto::Slo;

            let mut spec = spec("default-batch");
            spec.slos = vec![Slo::Completion {
                deadline: 18_300.0,
                on_time: None,
            }];
            assert_pinned("batch-deadline-between-samples", spec);
        }

        /// checkpoint のない batch で、書き込みの前に ack を返し、期限を 01:00 にする。書き込みが揃うのは 03:35 である (ADR-0055)。
        /// 最後の ack の時刻を完了としていたときは、始めた 00:30 に完了したことになり、「満たす」だった。
        #[test]
        fn 同値分割_書き込みの前に_ack_を返す_batch_で期限が_01_00_なら_同じバイト列() {
            use slo_wasm::dto::{AckOrder, Slo};

            let mut spec = spec("batch-with-frequencies");
            spec.faults_per_year = None;
            spec.stage.delivery.ack = AckOrder::BeforeEffect;
            spec.slos = vec![Slo::Completion {
                deadline: 3_600.0,
                on_time: None,
            }];
            assert_pinned("batch-ack-first-early-deadline", spec);
        }

        /// 同じ表の、ピーク 500 req/s の行。処理能力の 450 req/s を超えている。
        #[test]
        fn 同値分割_構想メモの_web_でピークが毎秒500件_なら_同じバイト列() {
            assert_pinned("memo-web-peak-500", scenes(memo_web(500.0, 2), &[3, 5]));
        }
    }

    /// 仕事量は、構成から決まる上限で縛る (ADR-0038)。
    mod 重い構成は打ち切って答えるか入口で断る {
        use serde_json::{Value, json};
        use slo_wasm::dto::{FaultTime, Number, Spec, Workload};

        use crate::fixtures::spec;
        use crate::setup::{findings, request};

        fn errors(spec: Spec) -> Value {
            let response: Value =
                serde_json::from_str(&slo_wasm::assess(&request(spec, 1))).expect("JSON");
            assert_eq!(response["error"]["kind"], "invalid", "{response}");
            response["error"]["errors"].clone()
        }

        /// 検査器は、処理役の番号の付け替えで移り合う状態を 1 つにまとめる (ADR-0045)。調べる状態の数は、台数で増えない。
        /// 100 万台でも、既定の 5 台と同じ 222 状態を調べて、判定する。まとめる前は、2 状態で打ち切っていた (ADR-0038)。
        #[test]
        fn 境界値_処理役が受理範囲の上限の100万台_なら_5台と同じ222状態をすべて調べて満たすと答える()
         {
            let mut spec = spec("default-web");
            spec.stage.pool.replicas = Number::Integer(1_000_000);
            let findings = findings(spec, 1);
            for safety in &findings[..2] {
                assert_eq!(safety["verdict"], "met");
                assert_eq!(safety["evidence"][0]["outcome"]["kind"], "holds");
                assert_eq!(safety["evidence"][0]["outcome"]["states"], 222);
            }
            assert_eq!(findings[2]["verdict"], "met");
            assert_eq!(findings[2]["evidence"][0]["outcome"]["states"], 54);
        }

        /// 毎秒 2,000 件を 2 回まで届ける。到着は 30 万件までなので、150 秒で止まる。
        /// 障害は 60 秒に起き、そのあと 240 秒を見届けられない。App は 200 台で、処理能力は足りている。
        #[test]
        fn 同値分割_毎秒2000件で障害のあと240秒を見届けられない_なら_打ち切ったと答えて判定しない()
        {
            let mut spec = spec("default-web");
            spec.workload = Workload::Open {
                normal: 2_000.0,
                peak: 2_000.0,
            };
            spec.stage.pool.replicas = Number::Integer(200);
            spec.scenarios.truncate(2);
            let findings = findings(spec, 1);
            let availability = &findings[4];
            assert_eq!(availability["requirement"]["slo"]["kind"], "availability");
            assert_eq!(availability["verdict"], "undetermined");
            let scenes: Vec<_> = availability["evidence"]
                .as_array()
                .expect("根拠の列")
                .iter()
                .filter(|evidence| evidence["kind"] == "simulated")
                .collect();
            assert_eq!(scenes[0]["observed"]["kind"], "steady");
            assert_eq!(scenes[0]["verdict"], "met");
            let allowance = &scenes[1]["observed"]["allowance"];
            assert_eq!(allowance["kind"], "cutShort");
            // 到着の間隔は乱数で決まる。30 万件が届くのは、150 秒の前後である。
            let observed = allowance["observed_seconds"].as_u64().expect("秒数");
            assert!((145..=155).contains(&observed), "{observed}");
            assert_eq!(scenes[1]["verdict"], "undetermined");
        }

        /// 送信が 10 回までなら、到着は 6 万件まで。毎秒 10,000 件なら約 6 秒で止まり、60 秒の障害に届かない。
        /// App は 400 台で、処理能力は足りている。
        #[test]
        fn 同値分割_毎秒1万件を10回まで届ける_なら_障害に届かなかったと答えて判定しない() {
            let mut spec = spec("default-web");
            spec.workload = Workload::Open {
                normal: 10_000.0,
                peak: 10_000.0,
            };
            spec.stage.delivery.max_attempts = Number::Integer(10);
            spec.stage.pool.replicas = Number::Integer(400);
            spec.scenarios.truncate(2);
            let findings = findings(spec, 1);
            let availability = &findings[4];
            assert_eq!(availability["verdict"], "undetermined");
            let allowance = &availability["evidence"][6]["observed"]["allowance"];
            assert_eq!(allowance["kind"], "faultNotReached", "{availability}");
            let observed = allowance["observed_seconds"].as_u64().expect("秒数");
            assert!((5..=7).contains(&observed), "{observed}");
        }

        #[test]
        fn デシジョンテーブル_場面が9個と_sweep_が65点と_item_が多すぎる_batch_なら_それぞれの誤り()
        {
            let mut scenes = spec("default-web");
            let first = scenes.scenarios[0].clone();
            scenes.scenarios = vec![first; 9];
            assert_eq!(
                errors(scenes),
                json!([{ "path": "scenarios", "violation": { "kind": "tooManyScenarios" } }])
            );

            let mut sweep = spec("default-batch");
            sweep.scenarios[1].faults[0].at = FaultTime::Sweep {
                points: Number::Integer(65),
            };
            assert_eq!(
                errors(sweep),
                json!([{ "path": "scenarios[1].faults", "violation": { "kind": "tooManySweepRuns" } }])
            );

            let mut items = spec("default-batch");
            items.workload = Workload::Backlog {
                items: Number::Integer(133_333),
                start: 1_800.0,
            };
            assert_eq!(
                errors(items),
                json!([{ "path": "scenarios", "violation": { "kind": "tooMuchWork" } }])
            );
        }
    }

    /// `docs/design.md` の batch の表の「effect の前に ack」。返事のあとで Worker が止まると、書き込みが失われる。
    mod batch_で_ack_を書き込みの前にするとデータ消失なしが破れる {
        use serde_json::Value;

        use crate::fixtures::read;
        use crate::setup::findings;

        #[test]
        fn 同値分割_既定の_batch_で_ack_を先に返す_なら_4手の反例と停止の場面の欠損1件以上で_not_met()
         {
            let built: Value = serde_json::from_str(&slo_wasm::batch_spec(&read(
                "batch/ack-before-write/input.json",
            )))
            .expect("JSON");
            let spec = serde_json::from_value(built["value"]["spec"].clone()).expect("Spec");
            let findings = findings(spec, 1);
            let lost = &findings[1];
            assert_eq!(lost["requirement"]["kind"], "noLostAckedWork");
            assert_eq!(lost["verdict"], "notMet");
            let trace: Vec<_> = lost["evidence"][0]["outcome"]["trace"]
                .as_array()
                .expect("反例")
                .iter()
                .map(|action| action["kind"].as_str().expect("kind"))
                .collect();
            assert_eq!(trace, ["dispatch", "start", "ack", "crash"]);
            assert_eq!(lost["evidence"][1]["observed"]["count"], 0);
            let swept = lost["evidence"][2]["observed"]["count"]
                .as_u64()
                .expect("件数");
            assert!(swept >= 1, "{swept}");
            // 二重書き込みは起きない。
            assert_eq!(findings[0]["verdict"], "met");
        }
    }

    mod spec_を渡すと要求ごとの所見を返す {
        use serde_json::{Value, json};

        use crate::fixtures::spec;
        use crate::setup::findings;

        fn verdicts(findings: &[Value]) -> Vec<(&str, &str)> {
            findings
                .iter()
                .map(|finding| {
                    let requirement = &finding["requirement"];
                    let slo = requirement["slo"]["kind"].as_str();
                    let kind = slo.or(requirement["kind"].as_str()).expect("kind がある");
                    (kind, finding["verdict"].as_str().expect("verdict がある"))
                })
                .collect()
        }

        /// 既定の Web は、App 5 台、retry 1 回、冪等あり、DB は同期複製。3 つの性質は成り立つ (`docs/design.md`)。
        /// App が 1 台止まっても処理能力は 600 req/s で、ピークの 300 req/s を処理できる。
        /// 全部が 2 回届いても 600 req/s で、処理能力の 750 req/s を下回るので、DB failover から回復する (ADR-0031)。
        #[test]
        fn 同値分割_既定の_web_なら_性質も処理能力も2つの_slo_も_met() {
            let findings = findings(spec("default-web"), 1);
            assert_eq!(
                verdicts(&findings),
                [
                    ("noDuplicateEffect", "met"),
                    ("noLostAckedWork", "met"),
                    ("alwaysCompletable", "met"),
                    ("capacity", "met"),
                    ("availability", "met"),
                    ("latency", "met"),
                ]
            );
        }

        fn scenes(finding: &Value) -> Vec<&Value> {
            let evidence = finding["evidence"].as_array().expect("根拠の列");
            evidence
                .iter()
                .filter(|evidence| evidence["kind"] == "simulated")
                .collect()
        }

        /// 場面は、通常とピークのそれぞれで、障害なし、App 1 台停止、DB の障害の順に 3 つずつ。
        /// 停止は retry が救うので何回でも許容でき、DB の障害は回数で答える (`docs/design.md`)。
        #[test]
        fn 同値分割_既定の_web_の_availability_なら_停止は何回でも_db_の障害は1回以上の回数でどの場面も_met()
         {
            let findings = findings(spec("default-web"), 1);
            let scenes = scenes(&findings[4]);
            let kinds: Vec<_> = scenes
                .iter()
                .map(|scene| {
                    let observed = &scene["observed"];
                    let allowance = observed["allowance"]["kind"].as_str();
                    allowance
                        .or(observed["kind"].as_str())
                        .expect("kind がある")
                })
                .collect();
            assert_eq!(
                kinds,
                [
                    "steady",
                    "unlimited",
                    "atMost",
                    "steady",
                    "unlimited",
                    "atMost"
                ]
            );
            for (index, scene) in (0..).zip(&scenes) {
                assert_eq!(scene["scenario"], json!(index));
                assert_eq!(scene["verdict"], "met");
            }
            for failover in [scenes[2], scenes[5]] {
                assert!(failover["observed"]["allowance"]["times"].as_u64() >= Some(1));
            }
        }

        /// 障害の場面の割合は、見せるだけで判定に使わない (ADR-0030)。
        #[test]
        fn 同値分割_既定の_web_の_latency_なら_障害のない2場面だけを判定し残りは判定に使わない() {
            let findings = findings(spec("default-web"), 1);
            let verdicts: Vec<_> = scenes(&findings[5])
                .iter()
                .map(|scene| {
                    assert_eq!(scene["observed"]["kind"], "within");
                    &scene["verdict"]
                })
                .collect();
            assert_eq!(
                verdicts,
                [
                    "met",
                    "notJudged",
                    "notJudged",
                    "met",
                    "notJudged",
                    "notJudged"
                ]
            );
        }

        /// 既定の batch は、checkpoint あり、冪等あり、Worker 3 台。期限は 06:00 で、最悪でも 5 時間 02 分に終わる。
        #[test]
        fn 同値分割_既定の_batch_なら_性質も_completion_も_met_で処理能力の所見はない() {
            let findings = findings(spec("default-batch"), 1);
            assert_eq!(
                verdicts(&findings),
                [
                    ("noDuplicateEffect", "met"),
                    ("noLostAckedWork", "met"),
                    ("alwaysCompletable", "met"),
                    ("completion", "met"),
                ]
            );
        }

        /// 計画の P9 の「実物」と同じ条件を、ネイティブでも確かめる。
        #[test]
        fn 同値分割_既定の_web_と_batch_なら_根拠が空の所見が1つもない() {
            for name in ["default-web", "default-batch"] {
                for finding in findings(spec(name), 1) {
                    let evidence = finding["evidence"].as_array().expect("根拠の列");
                    assert!(!evidence.is_empty(), "{finding}");
                }
            }
        }
    }

    /// 境界は、見積もりの 3 つの形を、そのまま JSON に書く (ADR-0046)。実物のエンジンを通して確かめる。
    mod 障害の頻度を書いた構成に負荷ごとの見積もりを返す {
        use serde_json::{Value, json};
        use slo_wasm::dto::{FaultsPerYear, Number, Spec};

        use crate::fixtures::spec;
        use crate::setup::findings;

        /// 既定の Web に、App の停止を年に `crashes` 回、DB の障害を年に `store_failures` 回と書く。
        fn rated(crashes: f64, store_failures: f64) -> Spec {
            Spec {
                faults_per_year: Some(FaultsPerYear {
                    processor_crashes: crashes,
                    store_failures,
                }),
                ..spec("default-web")
            }
        }

        fn basis(load: &str) -> Value {
            json!({ "kind": "load", "load": load })
        }

        /// Availability の所見の判定と、見積もりの前提と種類と判定を、根拠に並んだ順に返す。
        fn estimates(spec: Spec) -> (Value, Vec<(Value, Value, Value)>) {
            let findings = findings(spec, 1);
            let availability = &findings[4];
            assert_eq!(availability["requirement"]["slo"]["kind"], "availability");
            let estimates = availability["evidence"]
                .as_array()
                .expect("根拠の列")
                .iter()
                .filter(|evidence| evidence["kind"] == "estimated")
                .map(|evidence| {
                    (
                        evidence["basis"].clone(),
                        evidence["estimate"]["kind"].clone(),
                        evidence["verdict"].clone(),
                    )
                })
                .collect();
            (availability["verdict"].clone(), estimates)
        }

        /// ピークが占める時間の割合を書くと、通常とピークを混ぜた 1 つの見積もりになる (ADR-0049)。
        #[test]
        fn 同値分割_ピークが時間の1割と書く_なら_混ぜた見積もりが1つだけ出て_met() {
            let spec = Spec {
                peak_share: Some(0.1),
                ..rated(12.0, 2.0)
            };
            assert_eq!(
                estimates(spec),
                (
                    json!("met"),
                    vec![(
                        json!({ "kind": "mixed", "peak_share": 0.1 }),
                        json!("expected"),
                        json!("met")
                    )]
                )
            );
        }

        /// DB の障害が年に 150 回なら、ピークがずっと続くと予算を超える。ピークが 1 割なら、収まる。
        #[test]
        fn 同値分割_db_の障害が年に150回でピークが時間の1割_なら_混ぜた見積もりは_met() {
            let spec = Spec {
                peak_share: Some(0.1),
                ..rated(12.0, 150.0)
            };
            let (verdict, estimates) = estimates(spec);
            assert_eq!(verdict, json!("met"));
            assert_eq!(estimates.len(), 1);
            assert_eq!(estimates[0].2, json!("met"));
        }

        #[test]
        fn 同値分割_頻度を書かない既定の_web_なら_見積もりの根拠がない() {
            assert_eq!(estimates(spec("default-web")), (json!("met"), Vec::new()));
        }

        #[test]
        fn 同値分割_停止が年に12回で_db_の障害が年に2回_なら_通常とピークの順に見込みが出てどちらも_met()
         {
            assert_eq!(
                estimates(rated(12.0, 2.0)),
                (
                    json!("met"),
                    vec![
                        (basis("normal"), json!("expected"), json!("met")),
                        (basis("peak"), json!("expected"), json!("met")),
                    ]
                )
            );
        }

        /// 30 日に 12.3 回の見込み。ピークでは 9 回までしか入らない。場面はどれも満たすのままである。
        #[test]
        fn 同値分割_db_の障害が年に150回_なら_ピークの見積もりが_not_met_で所見も_not_met() {
            assert_eq!(
                estimates(rated(12.0, 150.0)),
                (
                    json!("notMet"),
                    vec![
                        (basis("normal"), json!("expected"), json!("met")),
                        (basis("peak"), json!("expected"), json!("notMet")),
                    ]
                )
            );
        }

        /// DB の障害だけを起こす場面を消す。1 回の損失を読む場面がない。
        #[test]
        fn 同値分割_db_の障害の頻度があるのにその場面がない_なら_unknown_で_undetermined() {
            let mut spec = rated(0.0, 1.0);
            spec.scenarios.retain(|scenario| {
                serde_json::to_string(scenario).is_ok_and(|json| !json.contains("storeFailure"))
            });
            assert_eq!(spec.scenarios.len(), 4);
            assert_eq!(
                estimates(spec),
                (
                    json!("undetermined"),
                    vec![
                        (basis("normal"), json!("unknown"), json!("undetermined")),
                        (basis("peak"), json!("unknown"), json!("undetermined")),
                    ]
                )
            );
        }

        /// 3 回まで届けると、DB の障害のあと、ピークでは再送が処理能力を超えて、失敗が収まらない。
        /// 毎秒 300 件が 3 回ずつ届くと 900 件で、処理能力は 750 件である。
        #[test]
        fn 同値分割_3回まで届ける構成で_db_の障害に頻度がある_なら_ピークは_unbounded_で_not_met() {
            let mut spec = rated(0.0, 1.0);
            spec.stage.delivery.max_attempts = Number::Integer(3);
            let (verdict, estimates) = estimates(spec);
            assert_eq!(verdict, json!("notMet"));
            assert_eq!(
                estimates.last(),
                Some(&(basis("peak"), json!("unbounded"), json!("notMet")))
            );
        }
    }

    /// 依頼は、構成を `spec` の下に持つ。構成の中の誤りの場所は、`parse_spec` と同じく、構成の中から数える。
    mod 依頼の知らない項目を_場所つきで返す {
        use serde_json::{Value, json};

        use crate::fixtures::spec;

        fn errors(request: &Value) -> Value {
            let response: Value =
                serde_json::from_str(&slo_wasm::assess(&request.to_string())).expect("JSON");
            assert_eq!(response["error"]["kind"], "invalid", "{response}");
            response["error"]["errors"].clone()
        }

        #[test]
        fn デシジョンテーブル_依頼に知らない項目を書く_構成の中に書く_なら_その名前と_構成の中から数えた場所()
         {
            let unknown =
                |path: &str| json!({ "path": path, "violation": { "kind": "unknownField" } });
            let mut request = json!({ "spec": spec("default-web"), "seed": 1 });
            request["seeds"] = json!([1, 2]);
            assert_eq!(errors(&request), json!([unknown("seeds")]));
            let mut inside = json!({ "spec": spec("default-web"), "seed": 1 });
            inside["spec"]["stage"]["pool"]["colour"] = json!("red");
            inside["spec"]["faults_per_year"] = json!(null);
            assert_eq!(errors(&inside), json!([unknown("stage.pool.colour")]));
        }
    }

    /// checkpoint のない batch は、Worker がどの時刻に止まっても、期限を過ぎる。頻度と目標を書くと、その確率で判定する (ADR-0048)。
    mod 目標と頻度を書いた_batch_に_期限に間に合う確率の見積もりを返す {
        use serde_json::{Value, json};
        use slo_wasm::dto::{Slo, Spec};

        use crate::fixtures::spec;
        use crate::setup::findings;

        fn completion(spec: Spec) -> Value {
            let findings = findings(spec, 2);
            let finding = findings.last().expect("所見がある").clone();
            assert_eq!(finding["requirement"]["slo"]["kind"], "completion");
            finding
        }

        fn with_objective(on_time: Option<f64>) -> Spec {
            let mut spec = spec("batch-with-frequencies");
            let [
                Slo::Completion {
                    on_time: objective, ..
                },
            ] = spec.slos.as_mut_slice()
            else {
                panic!("Completion が 1 つある");
            };
            *objective = on_time;
            spec
        }

        /// 実行は 11,111 秒で、年に 12 回の停止は、そのあいだに 0.0042 回起きる。間に合う確率は 0.9957 以上。
        #[test]
        fn 境界値_目標が0_9957と0_9958_なら_met_と_not_met_で障害の場面は判定に使わない() {
            for (objective, verdict) in [(0.9957, "met"), (0.9958, "notMet")] {
                let finding = completion(with_objective(Some(objective)));
                assert_eq!(finding["verdict"], verdict, "{objective}");
                let evidence = finding["evidence"].as_array().expect("根拠の列");
                assert_eq!(evidence[0]["verdict"], "met");
                assert_eq!(evidence[1]["verdict"], "notJudged");
                assert_eq!(evidence[2]["kind"], "estimated");
                assert_eq!(
                    evidence[2]["basis"],
                    json!({ "kind": "load", "load": "backlog" })
                );
                assert_eq!(evidence[2]["estimate"]["kind"], "onTime");
                assert_eq!(evidence[2]["estimate"]["objective"], json!(objective));
                assert_eq!(evidence[2]["verdict"], verdict);
            }
        }

        /// 目標を書かなければ、見積もらない。障害の場面が期限を過ぎるので、満たさない。
        #[test]
        fn 同値分割_目標を書かない_なら_見積もりはなく障害の場面で_not_met() {
            let finding = completion(with_objective(None));
            assert_eq!(finding["verdict"], "notMet");
            let evidence = finding["evidence"].as_array().expect("根拠の列");
            assert_eq!(evidence.len(), 2);
            assert_eq!(evidence[1]["verdict"], "notMet");
        }

        /// Storage の障害にも頻度を書くと、それを `Sweep` で試す場面が要る。既定の場面にはない。
        #[test]
        fn 同値分割_storage_の障害にも頻度を書く_なら_unknown_で_undetermined() {
            let mut spec = with_objective(Some(0.5));
            if let Some(rates) = spec.faults_per_year.as_mut() {
                rates.store_failures = 1.0;
            }
            let finding = completion(spec);
            assert_eq!(finding["verdict"], "undetermined");
            assert_eq!(
                finding["evidence"][2]["estimate"],
                json!({ "kind": "unknown" })
            );
        }
    }

    mod seed_だけで乱数の列が決まる {
        use crate::fixtures::spec;
        use crate::setup::findings;

        #[test]
        fn 同値分割_同じseedと違うseed_なら_同じ所見と違う所見() {
            let mut web = spec("default-web");
            web.scenarios.truncate(1);
            let run = |seed| findings(web.clone(), seed);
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
                let actual = format!("{}\n", slo_wasm::assess(&request));
                assert_eq!(actual, read(&format!("spec/{name}/output.json")), "{name}");
            }
        }
    }

    mod seed_は_u32_の整数だけを受け入れる {
        use serde_json::{Value, json};

        use crate::fixtures::spec;

        fn response(seed: &Value) -> Value {
            let request = json!({ "spec": spec("default-batch"), "seed": seed });
            serde_json::from_str(&slo_wasm::assess(&request.to_string())).expect("response is JSON")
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
mod dto_finding {
    use slo_assess::{Finding, findings};
    use slo_check::{CheckOutcome, CheckOutcomes};
    use slo_model::{Spec, validate};
    use slo_sim::Simulated;
    use slo_wasm::dto;

    use crate::fixtures::spec;

    pub fn validated(spec: dto::Spec) -> Spec {
        validate(&spec.into()).expect("規則を満たす構成")
    }

    /// 3 つの性質が、訪れた状態の数 1、2、3 で成り立つとして、所見を作る。
    pub fn findings_of(spec: &Spec, simulated: &[Simulated]) -> Vec<Finding> {
        let holds = |states| CheckOutcome::Holds {
            bounds: spec.faults(),
            states,
        };
        let checked = CheckOutcomes {
            no_duplicate_effect: holds(1),
            no_lost_acked_work: holds(2),
            always_completable: holds(3),
        };
        findings(spec, &checked, simulated)
    }

    pub fn web() -> Spec {
        validated(spec("default-web"))
    }

    mod 所見を取り違えずに写す {
        use serde_json::{Value, json};
        use slo_assess::{
            Assumption, AssumptionKind, Evidence, Finding, IncidentAllowance, NonEmpty, Observed,
            Quantity, Requirement, Tested, Verdict,
        };
        use slo_check::CheckOutcome;
        use slo_model::{Load, Seconds};
        use slo_sim::Completion;
        use slo_wasm::dto;

        use super::web;

        fn copied(finding: &Finding) -> Value {
            serde_json::to_value(dto::Finding::from(finding)).expect("finding is JSON")
        }

        fn finding(evidence: Evidence) -> Finding {
            Finding {
                requirement: Requirement::Capacity,
                verdict: Verdict::Met,
                evidence: NonEmpty::new(evidence, Vec::new()),
                assumptions: Vec::new(),
            }
        }

        fn seconds(value: f64) -> Seconds {
            Seconds::try_new(value).expect("365 日以内")
        }

        #[test]
        fn デシジョンテーブル_5通りの要求と3通りの判定_なら_それぞれの_kind_と名前() {
            let spec = web();
            let slo = json!({ "kind": "availability", "objective": 0.9995, "window": 2_592_000.0 });
            for (requirement, verdict, expected) in [
                (
                    Requirement::NoDuplicateEffect,
                    Verdict::Met,
                    (json!({ "kind": "noDuplicateEffect" }), "met"),
                ),
                (
                    Requirement::NoLostAckedWork,
                    Verdict::NotMet,
                    (json!({ "kind": "noLostAckedWork" }), "notMet"),
                ),
                (
                    Requirement::AlwaysCompletable,
                    Verdict::Undetermined,
                    (json!({ "kind": "alwaysCompletable" }), "undetermined"),
                ),
                (
                    Requirement::Capacity,
                    Verdict::Met,
                    (json!({ "kind": "capacity" }), "met"),
                ),
                (
                    Requirement::Slo(spec.slos()[0]),
                    Verdict::Met,
                    (json!({ "kind": "slo", "slo": slo }), "met"),
                ),
            ] {
                let computed = Evidence::Computed {
                    quantity: Quantity::ErrorBudgetSeconds,
                    value: 1.5,
                };
                let finding = Finding {
                    requirement,
                    verdict,
                    ..finding(computed)
                };
                assert_eq!(
                    copied(&finding),
                    json!({
                        "requirement": expected.0,
                        "verdict": expected.1,
                        "evidence": [{
                            "kind": "computed",
                            "quantity": { "kind": "errorBudgetSeconds" },
                            "value": 1.5,
                        }],
                        "assumptions": [],
                    })
                );
            }
        }

        #[test]
        fn デシジョンテーブル_4通りの計算した量_なら_それぞれの_kind_と負荷と値() {
            for (quantity, expected) in [
                (
                    Quantity::CapacityAfterCrashes,
                    json!({ "kind": "capacityAfterCrashes" }),
                ),
                (
                    Quantity::ErrorBudgetSeconds,
                    json!({ "kind": "errorBudgetSeconds" }),
                ),
                (
                    Quantity::ErrorBudgetItems { load: Load::Normal },
                    json!({ "kind": "errorBudgetItems", "load": "normal" }),
                ),
                (
                    Quantity::RecoveryMargin { load: Load::Peak },
                    json!({ "kind": "recoveryMargin", "load": "peak" }),
                ),
            ] {
                let value = -2.5;
                assert_eq!(
                    copied(&finding(Evidence::Computed { quantity, value }))["evidence"],
                    json!([{ "kind": "computed", "quantity": expected, "value": -2.5 }])
                );
            }
        }

        #[test]
        fn デシジョンテーブル_5通りの観測と5通りの回数の答えと4通りの場面の判定_なら_場面の添字とそれぞれの_kind_と数と判定()
         {
            let allowance = |allowance| Observed::Incident(allowance);
            let incident = |allowance: Value| json!({ "kind": "incident", "allowance": allowance });
            for (observed, expected) in [
                (Observed::NotMeasured, json!({ "kind": "notMeasured" })),
                (
                    Observed::Steady {
                        failed: 11,
                        arrivals: 12,
                    },
                    json!({ "kind": "steady", "failed": 11, "arrivals": 12 }),
                ),
                (
                    Observed::Within {
                        succeeded: 13,
                        arrivals: 14,
                    },
                    json!({ "kind": "within", "succeeded": 13, "arrivals": 14 }),
                ),
                (
                    Observed::Completion {
                        completion: Completion::At(seconds(15.5)),
                        worst_fault_times: vec![seconds(15.25), seconds(15.75)],
                    },
                    json!({
                        "kind": "completion",
                        "completion": { "kind": "at", "time": 15.5 },
                        "worst_fault_times": [15.25, 15.75],
                    }),
                ),
                (
                    Observed::Duplicates(18),
                    json!({ "kind": "duplicates", "count": 18 }),
                ),
                (Observed::Lost(19), json!({ "kind": "lost", "count": 19 })),
                (
                    allowance(IncidentAllowance::BaselineOverBudget {
                        failed: 16,
                        arrivals: 17,
                    }),
                    incident(json!({ "kind": "baselineOverBudget", "failed": 16, "arrivals": 17 })),
                ),
                (
                    allowance(IncidentAllowance::DoesNotRecover {
                        observed_seconds: 18,
                    }),
                    incident(json!({ "kind": "doesNotRecover", "observed_seconds": 18 })),
                ),
                (
                    allowance(IncidentAllowance::CutShort {
                        observed_seconds: 26,
                    }),
                    incident(json!({ "kind": "cutShort", "observed_seconds": 26 })),
                ),
                (
                    allowance(IncidentAllowance::FaultNotReached {
                        observed_seconds: 19,
                    }),
                    incident(json!({ "kind": "faultNotReached", "observed_seconds": 19 })),
                ),
                (
                    allowance(IncidentAllowance::Unlimited),
                    incident(json!({ "kind": "unlimited" })),
                ),
                (
                    allowance(IncidentAllowance::AtMost {
                        times: 20,
                        lost: 21,
                        recovered_after: seconds(22.5),
                    }),
                    incident(json!({
                        "kind": "atMost",
                        "times": 20,
                        "lost": 21,
                        "recovered_after": 22.5,
                    })),
                ),
            ] {
                for (verdict, name) in [
                    (Some(Verdict::Met), "met"),
                    (Some(Verdict::NotMet), "notMet"),
                    (Some(Verdict::Undetermined), "undetermined"),
                    (None, "notJudged"),
                ] {
                    let simulated = Evidence::Simulated {
                        scenario: 23,
                        observed: observed.clone(),
                        verdict,
                    };
                    assert_eq!(
                        copied(&finding(simulated))["evidence"],
                        json!([{
                            "kind": "simulated",
                            "scenario": 23,
                            "observed": expected,
                            "verdict": name,
                        }])
                    );
                }
            }
        }

        #[test]
        fn 同値分割_検査の結果と計算の2つの根拠_なら_検査の応答と同じ形で順に並ぶ() {
            let bounds = web().faults();
            let checked = Evidence::Checked(CheckOutcome::Holds { bounds, states: 24 });
            let quantity = Quantity::CapacityAfterCrashes;
            let value = 25.0;
            let mut finding = finding(checked.clone());
            finding.evidence = NonEmpty::new(checked, vec![Evidence::Computed { quantity, value }]);
            assert_eq!(
                copied(&finding)["evidence"],
                json!([
                    {
                        "kind": "checked",
                        "outcome": {
                            "kind": "holds",
                            "bounds": { "processor_crashes": 1, "store_failures": 1 },
                            "states": 24,
                        },
                    },
                    {
                        "kind": "computed",
                        "quantity": { "kind": "capacityAfterCrashes" },
                        "value": 25.0,
                    },
                ])
            );
        }

        #[test]
        fn デシジョンテーブル_2通りの仮定と3通りの確かめた結果_なら_それぞれの名前と_kind_と数() {
            let computed = Evidence::Computed {
                quantity: Quantity::ErrorBudgetSeconds,
                value: 1.5,
            };
            let mut finding = finding(computed);
            let (timely, restored) = (
                AssumptionKind::TimelyTimeouts,
                AssumptionKind::RestoredBetweenIncidents,
            );
            finding.assumptions = [
                (timely, Tested::NotTested),
                (restored, Tested::Held),
                (
                    timely,
                    Tested::Broken {
                        times: 26,
                        scenario: 27,
                    },
                ),
            ]
            .map(|(kind, tested)| Assumption { kind, tested })
            .to_vec();
            assert_eq!(
                copied(&finding)["assumptions"],
                json!([
                    { "kind": "timelyTimeouts", "tested": { "kind": "notTested" } },
                    { "kind": "restoredBetweenIncidents", "tested": { "kind": "held" } },
                    {
                        "kind": "timelyTimeouts",
                        "tested": { "kind": "broken", "times": 26, "scenario": 27 },
                    },
                ])
            );
        }
    }

    mod どの構成と結果からも無限大と_nan_のない_json_を作り読み戻せる {
        use proptest::collection::vec;
        use proptest::option;
        use proptest::prelude::*;
        use serde_json::Value;
        use slo_model::Seconds;
        use slo_sim::{Completion, Counts, Incident, Recovery, Simulated, Within};
        use slo_wasm::dto::{self, Number, ServiceTime, Slo, Workload};

        use super::{findings_of, validated};
        use crate::fixtures::spec;
        use crate::shared::config;

        /// `serde_json` は、無限大と NaN を `null` と書く。所見の型に `null` になる項目はない。
        fn has_null(value: &Value) -> bool {
            match value {
                Value::Null => true,
                Value::Array(values) => values.iter().any(has_null),
                Value::Object(fields) => fields.values().any(has_null),
                Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
            }
        }

        fn seconds() -> impl Strategy<Value = Seconds> {
            (0.0..=Seconds::MAX.get()).prop_map(|value| Seconds::try_new(value).expect("範囲内"))
        }

        fn counts() -> impl Strategy<Value = Counts> {
            let within = (seconds(), any::<u32>()).prop_map(|(threshold, succeeded)| Within {
                threshold,
                succeeded,
            });
            let small = prop_oneof![Just(0), Just(1), any::<u32>()];
            (vec(small, 7), vec(within, 0..3)).prop_map(|(numbers, within)| Counts {
                arrivals: numbers[0],
                succeeded: numbers[1],
                gave_up: numbers[2],
                pending: numbers[3],
                duplicates: numbers[4],
                lost: numbers[5],
                within,
                live_timeouts: numbers[6],
            })
        }

        fn incident() -> impl Strategy<Value = Incident> {
            let recovery = prop_oneof![
                (seconds(), prop_oneof![Just(0), Just(1), any::<u32>()]).prop_map(
                    |(after, extra_failures)| Recovery::Recovered {
                        after,
                        extra_failures,
                    }
                ),
                Just(Recovery::DoesNotRecover),
                Just(Recovery::CutShort),
                Just(Recovery::FaultNotReached),
            ];
            (prop_oneof![Just(0), any::<u32>()], recovery).prop_map(
                |(baseline_failures, recovery)| Incident {
                    baseline_failures,
                    recovery,
                },
            )
        }

        fn simulated() -> impl Strategy<Value = Simulated> {
            let completion = prop_oneof![
                seconds().prop_map(Completion::At),
                Just(Completion::AfterMaxSeconds),
                Just(Completion::Never),
            ];
            prop_oneof![
                (any::<u32>(), counts(), option::of(incident())).prop_map(
                    |(observed_seconds, counts, incident)| Simulated::Open {
                        observed_seconds,
                        counts,
                        incident,
                    }
                ),
                (counts(), completion, vec(seconds(), 0..3)).prop_map(
                    |(counts, completion, worst_fault_times)| Simulated::Backlog {
                        counts,
                        completion,
                        worst_fault_times,
                        swept: Vec::new(),
                    }
                ),
            ]
        }

        /// 既定の Web の数を、値の型の受理範囲の端まで動かす (ADR-0023)。
        fn extreme_web() -> impl Strategy<Value = dto::Spec> {
            let positive = |max: f64| prop_oneof![Just(5e-324), Just(max), 5e-324..=max];
            let count = prop_oneof![Just(1), Just(1_000_000), 1..=1_000_000_u32];
            let ratio = prop_oneof![Just(0.0), Just(1.0), 0.0..=1.0];
            // 障害の頻度。書かない構成と、範囲の両端を含める。見積もりの数も、有限でなければならない。
            let per_year = || prop_oneof![Just(0.0), Just(1_000_000.0), 0.0..=1_000_000.0];
            (
                (positive(31_536_000.0), count.clone(), count, 1..=10_u32),
                // 停止の回数の上限は、16 回まで (ADR-0059)。
                (positive(10_000.0), positive(10_000.0), 0..=16_u32),
                (ratio.clone(), positive(31_536_000.0), ratio),
                any::<bool>(),
                option::of((per_year(), per_year())),
            )
                .prop_map(
                    |(
                        (mean, replicas, concurrency, max_attempts),
                        (rate_a, rate_b, crashes),
                        (objective, window, latency_objective),
                        fixed,
                        rates,
                    )| {
                        let mut spec = spec("default-web");
                        spec.faults_per_year =
                            rates.map(|(processor_crashes, store_failures)| dto::FaultsPerYear {
                                processor_crashes,
                                store_failures,
                            });
                        spec.stage.pool.service = if fixed {
                            ServiceTime::Fixed { time: mean }
                        } else {
                            ServiceTime::Exponential { mean }
                        };
                        spec.stage.pool.replicas = Number::Integer(replicas);
                        spec.stage.pool.concurrency = Number::Integer(concurrency);
                        spec.stage.delivery.max_attempts = Number::Integer(max_attempts);
                        spec.workload = Workload::Open {
                            normal: rate_a.min(rate_b),
                            peak: rate_a.max(rate_b),
                        };
                        spec.faults.processor_crashes = Number::Integer(crashes);
                        spec.slos = vec![
                            Slo::Availability { objective, window },
                            Slo::Latency {
                                threshold: window,
                                objective: latency_objective,
                            },
                        ];
                        spec.scenarios
                            .iter_mut()
                            .for_each(|scenario| scenario.faults.clear());
                        spec
                    },
                )
        }

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_受理範囲の端までの_web_と任意の6場面の結果_なら_null_がなく元の値と等しい(
                spec in extreme_web(),
                simulated in vec(simulated(), 6),
            ) {
                let findings = findings_of(&validated(spec), &simulated);
                let findings: Vec<_> = findings.iter().map(dto::Finding::from).collect();
                let json = serde_json::to_string(&findings).expect("findings are JSON");
                let value: Value = serde_json::from_str(&json).expect("JSON");
                prop_assert!(!has_null(&value), "{}", json);
                prop_assert_eq!(serde_json::from_str::<Vec<dto::Finding>>(&json).expect("same shape"), findings);
            }

            #[test]
            fn 性質_任意のseedの依頼_なら_元の値と等しい(seed in any::<u32>()) {
                let request = dto::AssessRequest { spec: spec("default-web"), seed };
                let json = serde_json::to_string(&request).expect("request is JSON");
                prop_assert_eq!(serde_json::from_str::<dto::AssessRequest>(&json).expect("same shape"), request);
            }
        }
    }
}
