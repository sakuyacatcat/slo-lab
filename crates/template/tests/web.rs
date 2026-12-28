#[cfg(test)]
mod web {
    use slo_model::{Attempts, Count, Rate, Ratio, Replication, Seconds, StoreNodes};
    use slo_template::WebInput;

    /// 構想メモの Web の例。App 3 台、DB は同期複製、retry は 1 回。
    fn input() -> WebInput {
        WebInput {
            normal_traffic: Rate::try_new(200.0).unwrap(),
            peak_traffic: Rate::try_new(450.0).unwrap(),
            app_replicas: Count::try_new(3).unwrap(),
            app_concurrency: Count::try_new(3).unwrap(),
            mean_processing_time: Seconds::try_new(0.02).unwrap(),
            client_timeout: Seconds::try_new(1.0).unwrap(),
            max_attempts: Attempts::try_new(2).unwrap(),
            db: StoreNodes::Standby {
                replication: Replication::Sync,
                failover: Seconds::try_new(30.0).unwrap(),
            },
            idempotent_write: true,
            availability_objective: Ratio::try_new(0.9995).unwrap(),
            availability_window: Seconds::try_new(2_592_000.0).unwrap(),
            latency_threshold: Seconds::try_new(0.3).unwrap(),
            latency_objective: Ratio::try_new(0.99).unwrap(),
        }
    }

    mod 利用者の言葉を_open_の_spec_に写す {
        use slo_model::unvalidated as raw;
        use slo_model::{Fault, Load, Replication, Seconds, StoreNodes, validate};
        use slo_template::{WebInput, web};

        use super::input;

        fn scenario(load: Load, fault: Option<Fault>) -> raw::Scenario {
            raw::Scenario {
                load,
                faults: fault
                    .map(|fault| raw::TimedFault {
                        fault,
                        at: raw::FaultTime::At(60.0),
                    })
                    .into_iter()
                    .collect(),
            }
        }

        fn expected() -> raw::Spec {
            raw::Spec {
                peak_share: None,
                faults_per_year: None,
                stage: raw::Stage {
                    delivery: raw::Delivery {
                        max_attempts: 2.0,
                        redelivery: raw::Redelivery::ClientRetry { timeout: 1.0 },
                        ack: raw::AckOrder::AfterEffect { effect_at: 0.8 },
                    },
                    pool: raw::Pool {
                        replicas: 3.0,
                        concurrency: 3.0,
                        service: raw::ServiceTime::Exponential { mean: 0.02 },
                    },
                    store: raw::Store {
                        nodes: raw::StoreNodes::Standby {
                            replication: raw::Replication::Sync,
                            failover: 30.0,
                        },
                        idempotent_effect: true,
                    },
                },
                workload: raw::Workload::Open {
                    normal: 200.0,
                    peak: 450.0,
                },
                slos: vec![
                    raw::Slo::Availability {
                        objective: 0.9995,
                        window: 2_592_000.0,
                    },
                    raw::Slo::Latency {
                        threshold: 0.3,
                        objective: 0.99,
                    },
                ],
                faults: raw::FaultBounds {
                    processor_crashes: 1.0,
                    store_failures: 1.0,
                },
                scenarios: vec![
                    scenario(Load::Normal, None),
                    scenario(Load::Normal, Some(Fault::ProcessorCrash)),
                    scenario(Load::Normal, Some(Fault::StoreFailure)),
                    scenario(Load::Peak, None),
                    scenario(Load::Peak, Some(Fault::ProcessorCrash)),
                    scenario(Load::Peak, Some(Fault::StoreFailure)),
                ],
            }
        }

        #[test]
        fn 同値分割_構想メモの構成_なら_負荷2通りと障害3通りの6場面を持つ() {
            let spec = web(input()).expect("規則を満たす");
            assert_eq!(Ok(spec), validate(&expected()));
        }

        #[test]
        fn デシジョンテーブル_db_の構成_なら_同じ構成の_store() {
            let lag = Seconds::try_new(0.5).unwrap();
            let failover = Seconds::try_new(30.0).unwrap();
            for (db, nodes) in [
                (StoreNodes::Single, raw::StoreNodes::Single),
                (
                    StoreNodes::Standby {
                        replication: Replication::Async { lag },
                        failover,
                    },
                    raw::StoreNodes::Standby {
                        replication: raw::Replication::Async { lag: 0.5 },
                        failover: 30.0,
                    },
                ),
            ] {
                let mut expected = expected();
                expected.stage.store.nodes = nodes;
                let spec = web(WebInput { db, ..input() }).expect("規則を満たす");
                assert_eq!(Ok(spec), validate(&expected));
            }
        }
    }

    mod ほかの_spec_と同じ検証を通す {
        use slo_model::{Count, Rate, Violation};
        use slo_template::{WebInput, web};

        use super::input;

        #[test]
        fn 同値分割_app_が0台で通常より小さいピーク_なら_両方の誤りを返す() {
            let errors: Vec<_> = web(WebInput {
                app_replicas: Count::try_new(0).unwrap(),
                peak_traffic: Rate::try_new(100.0).unwrap(),
                ..input()
            })
            .expect_err("規則を破っている")
            .into_iter()
            .map(|error| (error.path.to_string(), error.violation))
            .collect();
            assert_eq!(
                errors,
                [
                    ("stage.pool.replicas".to_owned(), Violation::Zero),
                    ("workload.peak".to_owned(), Violation::PeakBelowNormal),
                ]
            );
        }
    }

    mod 画面を開いた直後に出す構成を返す {
        use slo_model::{Count, Rate, Workload};
        use slo_template::{WebInput, default_web, web};

        use super::input;

        /// 構想メモの例から、ピークを 300 req/s に下げ、App を 5 台に増やした (ADR-0031)。
        #[test]
        fn 同値分割_default_web_なら_構想メモの例のピークを300にして_app_を5台にした構成() {
            let expected = web(WebInput {
                peak_traffic: Rate::try_new(300.0).unwrap(),
                app_replicas: Count::try_new(5).unwrap(),
                ..input()
            });
            let spec = default_web().expect("規則を満たす");
            assert_eq!(Ok(&spec), expected.as_ref());
            assert_eq!(spec.stage().pool().replicas().get(), 5);
            let Workload::Open { normal, peak } = spec.workload() else {
                panic!("到着が続く構成");
            };
            assert_eq!((normal.get(), peak.get()), (200.0, 300.0));
        }
    }
}
