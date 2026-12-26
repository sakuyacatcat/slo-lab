#[cfg(test)]
mod specs {
    use slo_model::unvalidated as raw;
    use slo_model::{
        AckOrder, Fault, FaultTime, Load, Redelivery, Replication, ServiceTime, Slo, Spec,
        StoreNodes, Workload,
    };

    /// 規則をすべて満たす Web の構成。
    pub fn open() -> raw::Spec {
        raw::Spec {
            stage: raw::Stage {
                delivery: raw::Delivery {
                    max_attempts: 2,
                    redelivery: raw::Redelivery::ClientRetry { timeout: 1.0 },
                    ack: raw::AckOrder::AfterEffect { effect_at: 0.8 },
                },
                pool: raw::Pool {
                    replicas: 3,
                    concurrency: 4,
                    service: raw::ServiceTime::Exponential { mean: 0.02 },
                },
                store: raw::Store {
                    nodes: raw::StoreNodes::Standby {
                        replication: raw::Replication::Async { lag: 0.5 },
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
                processor_crashes: 2,
                store_failures: 1,
            },
            scenarios: vec![
                scenario(Load::Normal, &[]),
                scenario(Load::Peak, &[(Fault::ProcessorCrash, 60.0)]),
                scenario(
                    Load::Normal,
                    &[(Fault::StoreFailure, 70.0), (Fault::ProcessorCrash, 80.0)],
                ),
            ],
        }
    }

    /// 規則をすべて満たす batch の構成。enum は、`open` と違う variant を選ぶ。
    pub fn backlog() -> raw::Spec {
        raw::Spec {
            stage: raw::Stage {
                delivery: raw::Delivery {
                    max_attempts: 5,
                    redelivery: raw::Redelivery::Visibility { timeout: 120.0 },
                    ack: raw::AckOrder::BeforeEffect,
                },
                pool: raw::Pool {
                    replicas: 3,
                    concurrency: 1,
                    service: raw::ServiceTime::Fixed(33.0),
                },
                store: raw::Store {
                    nodes: raw::StoreNodes::Standby {
                        replication: raw::Replication::Sync,
                        failover: 10.0,
                    },
                    idempotent_effect: false,
                },
            },
            workload: raw::Workload::Backlog {
                items: 1_000,
                start: 1_800.0,
            },
            slos: vec![raw::Slo::Completion { deadline: 21_600.0 }],
            faults: raw::FaultBounds {
                processor_crashes: 1,
                store_failures: 0,
            },
            scenarios: vec![raw::Scenario {
                load: Load::Backlog,
                faults: vec![raw::TimedFault {
                    fault: Fault::ProcessorCrash,
                    at: raw::FaultTime::Sweep { points: 8 },
                }],
            }],
        }
    }

    pub fn scenario(load: Load, faults: &[(Fault, f64)]) -> raw::Scenario {
        raw::Scenario {
            load,
            faults: faults
                .iter()
                .map(|&(fault, at)| raw::TimedFault {
                    fault,
                    at: raw::FaultTime::At(at),
                })
                .collect(),
        }
    }

    /// 公開された getter だけで、検証前の形に読み戻す。
    pub fn read_back(spec: &Spec) -> raw::Spec {
        let delivery = spec.stage().delivery();
        let pool = spec.stage().pool();
        let store = spec.stage().store();
        raw::Spec {
            stage: raw::Stage {
                delivery: raw::Delivery {
                    max_attempts: delivery.max_attempts().get(),
                    redelivery: match delivery.redelivery() {
                        Redelivery::ClientRetry { timeout } => raw::Redelivery::ClientRetry {
                            timeout: timeout.get(),
                        },
                        Redelivery::Visibility { timeout } => raw::Redelivery::Visibility {
                            timeout: timeout.get(),
                        },
                    },
                    ack: match delivery.ack() {
                        AckOrder::AfterEffect { effect_at } => raw::AckOrder::AfterEffect {
                            effect_at: effect_at.get(),
                        },
                        AckOrder::BeforeEffect => raw::AckOrder::BeforeEffect,
                    },
                },
                pool: raw::Pool {
                    replicas: pool.replicas().get(),
                    concurrency: pool.concurrency().get(),
                    service: match pool.service() {
                        ServiceTime::Exponential { mean } => {
                            raw::ServiceTime::Exponential { mean: mean.get() }
                        }
                        ServiceTime::Fixed(time) => raw::ServiceTime::Fixed(time.get()),
                    },
                },
                store: raw::Store {
                    nodes: match store.nodes() {
                        StoreNodes::Single => raw::StoreNodes::Single,
                        StoreNodes::Standby {
                            replication,
                            failover,
                        } => raw::StoreNodes::Standby {
                            replication: match replication {
                                Replication::Sync => raw::Replication::Sync,
                                Replication::Async { lag } => {
                                    raw::Replication::Async { lag: lag.get() }
                                }
                            },
                            failover: failover.get(),
                        },
                    },
                    idempotent_effect: store.idempotent_effect(),
                },
            },
            workload: match spec.workload() {
                Workload::Open { normal, peak } => raw::Workload::Open {
                    normal: normal.get(),
                    peak: peak.get(),
                },
                Workload::Backlog { items, start } => raw::Workload::Backlog {
                    items: items.get(),
                    start: start.get(),
                },
            },
            slos: spec
                .slos()
                .iter()
                .map(|slo| match *slo {
                    Slo::Availability { objective, window } => raw::Slo::Availability {
                        objective: objective.get(),
                        window: window.get(),
                    },
                    Slo::Latency {
                        threshold,
                        objective,
                    } => raw::Slo::Latency {
                        threshold: threshold.get(),
                        objective: objective.get(),
                    },
                    Slo::Completion { deadline } => raw::Slo::Completion {
                        deadline: deadline.get(),
                    },
                })
                .collect(),
            faults: raw::FaultBounds {
                processor_crashes: spec.faults().processor_crashes().get(),
                store_failures: spec.faults().store_failures().get(),
            },
            scenarios: spec
                .scenarios()
                .iter()
                .map(|scenario| raw::Scenario {
                    load: scenario.load(),
                    faults: scenario
                        .faults()
                        .iter()
                        .map(|timed| raw::TimedFault {
                            fault: timed.fault(),
                            at: match timed.at() {
                                FaultTime::At(time) => raw::FaultTime::At(time.get()),
                                FaultTime::Sweep { points } => raw::FaultTime::Sweep {
                                    points: points.get(),
                                },
                            },
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod validate {
    use slo_model::unvalidated as raw;
    use slo_model::{Violation, validate};

    /// 誤りの一覧を、表示した場所と種類の組にする。受け入れたら空になる。
    fn errors(spec: &raw::Spec) -> Vec<(String, Violation)> {
        match validate(spec) {
            Ok(_) => Vec::new(),
            Err(errors) => {
                assert!(!errors.is_empty(), "誤りのない Err");
                errors
                    .into_iter()
                    .map(|error| (error.path.to_string(), error.violation))
                    .collect()
            }
        }
    }

    fn error(path: &str, violation: Violation) -> (String, Violation) {
        (path.to_owned(), violation)
    }

    mod 規則を満たす入力から同じ値の_spec_を作る {
        use slo_model::unvalidated as raw;
        use slo_model::validate;

        use crate::specs::{backlog, open, read_back};

        #[test]
        fn 同値分割_open_の構成_なら_getter_で同じ値が読める() {
            let spec = validate(&open()).expect("規則を満たす");
            assert_eq!(read_back(&spec), open());
        }

        #[test]
        fn 同値分割_backlog_の構成_なら_getter_で同じ値が読める() {
            let spec = validate(&backlog()).expect("規則を満たす");
            assert_eq!(read_back(&spec), backlog());
        }

        #[test]
        fn 同値分割_複製のない_store_なら_getter_で同じ値が読める() {
            let mut single = open();
            single.stage.store.nodes = raw::StoreNodes::Single;
            let spec = validate(&single).expect("規則を満たす");
            assert_eq!(read_back(&spec), single);
        }
    }

    mod 受理範囲の外の値を場所と型の名前で返す {
        use slo_model::unvalidated as raw;
        use slo_model::{OutOfRange, Violation};

        use super::{error, errors};
        use crate::specs::{backlog, open};

        type Case = (fn(&mut raw::Spec), &'static str, OutOfRange);

        fn check(valid: &raw::Spec, cases: &[Case]) {
            for (break_field, path, out_of_range) in cases {
                let mut spec = valid.clone();
                break_field(&mut spec);
                assert_eq!(
                    errors(&spec),
                    [error(path, Violation::Value(*out_of_range))]
                );
            }
        }

        #[test]
        fn デシジョンテーブル_open_の構成の数値の項目_なら_その項目だけを返す() {
            check(
                &open(),
                &[
                    (
                        |spec| spec.stage.delivery.max_attempts = 11,
                        "stage.delivery.max_attempts",
                        OutOfRange::Attempts,
                    ),
                    (
                        |spec| {
                            spec.stage.delivery.redelivery =
                                raw::Redelivery::ClientRetry { timeout: f64::NAN };
                        },
                        "stage.delivery.redelivery.timeout",
                        OutOfRange::Seconds,
                    ),
                    (
                        |spec| {
                            spec.stage.delivery.ack = raw::AckOrder::AfterEffect { effect_at: 1.1 };
                        },
                        "stage.delivery.ack.effect_at",
                        OutOfRange::Ratio,
                    ),
                    (
                        |spec| spec.stage.pool.replicas = 1_000_001,
                        "stage.pool.replicas",
                        OutOfRange::Count,
                    ),
                    (
                        |spec| spec.stage.pool.concurrency = 1_000_001,
                        "stage.pool.concurrency",
                        OutOfRange::Count,
                    ),
                    (
                        |spec| {
                            spec.stage.pool.service = raw::ServiceTime::Exponential { mean: -0.1 };
                        },
                        "stage.pool.service.mean",
                        OutOfRange::Seconds,
                    ),
                    (
                        |spec| {
                            spec.stage.store.nodes = raw::StoreNodes::Standby {
                                replication: raw::Replication::Async { lag: -0.1 },
                                failover: 30.0,
                            };
                        },
                        "stage.store.nodes.replication.lag",
                        OutOfRange::Seconds,
                    ),
                    (
                        |spec| {
                            spec.stage.store.nodes = raw::StoreNodes::Standby {
                                replication: raw::Replication::Sync,
                                failover: -0.1,
                            };
                        },
                        "stage.store.nodes.failover",
                        OutOfRange::Seconds,
                    ),
                    (
                        |spec| {
                            spec.workload = raw::Workload::Open {
                                normal: 0.0,
                                peak: 450.0,
                            };
                        },
                        "workload.normal",
                        OutOfRange::Rate,
                    ),
                    (
                        |spec| {
                            spec.workload = raw::Workload::Open {
                                normal: 200.0,
                                peak: 10_001.0,
                            };
                        },
                        "workload.peak",
                        OutOfRange::Rate,
                    ),
                    (
                        |spec| {
                            spec.slos[0] = raw::Slo::Availability {
                                objective: 99.95,
                                window: 60.0,
                            };
                        },
                        "slos[0].objective",
                        OutOfRange::Ratio,
                    ),
                    (
                        |spec| {
                            spec.slos[0] = raw::Slo::Availability {
                                objective: 0.9995,
                                window: 31_536_001.0,
                            };
                        },
                        "slos[0].window",
                        OutOfRange::Seconds,
                    ),
                    (
                        |spec| {
                            spec.slos[1] = raw::Slo::Latency {
                                threshold: -0.1,
                                objective: 0.99,
                            };
                        },
                        "slos[1].threshold",
                        OutOfRange::Seconds,
                    ),
                    (
                        |spec| {
                            spec.slos[1] = raw::Slo::Latency {
                                threshold: 0.3,
                                objective: 99.0,
                            };
                        },
                        "slos[1].objective",
                        OutOfRange::Ratio,
                    ),
                    (
                        |spec| spec.faults.processor_crashes = 1_000_001,
                        "faults.processor_crashes",
                        OutOfRange::Count,
                    ),
                    (
                        |spec| spec.faults.store_failures = 1_000_001,
                        "faults.store_failures",
                        OutOfRange::Count,
                    ),
                    (
                        |spec| spec.scenarios[2].faults[0].at = raw::FaultTime::At(-0.1),
                        "scenarios[2].faults[0].at",
                        OutOfRange::Seconds,
                    ),
                ],
            );
        }

        #[test]
        fn デシジョンテーブル_backlog_の構成だけにある数値の項目_なら_その項目だけを返す() {
            check(
                &backlog(),
                &[
                    (
                        |spec| {
                            spec.stage.delivery.redelivery = raw::Redelivery::Visibility {
                                timeout: f64::INFINITY,
                            };
                        },
                        "stage.delivery.redelivery.timeout",
                        OutOfRange::Seconds,
                    ),
                    (
                        |spec| spec.stage.pool.service = raw::ServiceTime::Fixed(-0.1),
                        "stage.pool.service",
                        OutOfRange::Seconds,
                    ),
                    (
                        |spec| {
                            spec.workload = raw::Workload::Backlog {
                                items: 1_000_001,
                                start: 1_800.0,
                            };
                        },
                        "workload.items",
                        OutOfRange::Count,
                    ),
                    (
                        |spec| {
                            spec.workload = raw::Workload::Backlog {
                                items: 1_000,
                                start: -0.1,
                            };
                        },
                        "workload.start",
                        OutOfRange::Seconds,
                    ),
                    (
                        |spec| spec.slos[0] = raw::Slo::Completion { deadline: -0.1 },
                        "slos[0].deadline",
                        OutOfRange::Seconds,
                    ),
                    (
                        |spec| {
                            spec.scenarios[0].faults[0].at =
                                raw::FaultTime::Sweep { points: 1_000_001 };
                        },
                        "scenarios[0].faults[0].at.points",
                        OutOfRange::Count,
                    ),
                ],
            );
        }
    }

    mod 零に意味がない項目の_0_を拒否する {
        use slo_model::Violation;
        use slo_model::unvalidated as raw;

        use super::{error, errors};
        use crate::specs::{backlog, open};

        #[test]
        fn 境界値_client_の_timeout_が0_なら_zero() {
            let mut spec = open();
            spec.stage.delivery.redelivery = raw::Redelivery::ClientRetry { timeout: 0.0 };
            assert_eq!(
                errors(&spec),
                [error("stage.delivery.redelivery.timeout", Violation::Zero)]
            );
        }

        #[test]
        fn 境界値_visibility_timeout_が0_なら_zero() {
            let mut spec = backlog();
            spec.stage.delivery.redelivery = raw::Redelivery::Visibility { timeout: 0.0 };
            assert_eq!(
                errors(&spec),
                [error("stage.delivery.redelivery.timeout", Violation::Zero)]
            );
        }

        #[test]
        fn 境界値_処理時間の平均が0_なら_zero() {
            let mut spec = open();
            spec.stage.pool.service = raw::ServiceTime::Exponential { mean: 0.0 };
            assert_eq!(
                errors(&spec),
                [error("stage.pool.service.mean", Violation::Zero)]
            );
        }

        #[test]
        fn 境界値_固定の処理時間が0_なら_zero() {
            let mut spec = backlog();
            spec.stage.pool.service = raw::ServiceTime::Fixed(0.0);
            assert_eq!(
                errors(&spec),
                [error("stage.pool.service", Violation::Zero)]
            );
        }

        #[test]
        fn 境界値_処理役の数が0_なら_zero() {
            let mut spec = open();
            spec.stage.pool.replicas = 0;
            assert_eq!(
                errors(&spec),
                [error("stage.pool.replicas", Violation::Zero)]
            );
        }

        #[test]
        fn 境界値_同時処理数が0_なら_zero() {
            let mut spec = open();
            spec.stage.pool.concurrency = 0;
            assert_eq!(
                errors(&spec),
                [error("stage.pool.concurrency", Violation::Zero)]
            );
        }

        #[test]
        fn 境界値_item_の数が0_なら_zero() {
            let mut spec = backlog();
            spec.workload = raw::Workload::Backlog {
                items: 0,
                start: 1_800.0,
            };
            assert_eq!(errors(&spec), [error("workload.items", Violation::Zero)]);
        }

        #[test]
        fn 境界値_availability_の期間が0_なら_zero() {
            let mut spec = open();
            spec.slos[0] = raw::Slo::Availability {
                objective: 0.9995,
                window: 0.0,
            };
            assert_eq!(errors(&spec), [error("slos[0].window", Violation::Zero)]);
        }

        #[test]
        fn 境界値_latency_の閾値が0_なら_zero() {
            let mut spec = open();
            spec.slos[1] = raw::Slo::Latency {
                threshold: 0.0,
                objective: 0.99,
            };
            assert_eq!(errors(&spec), [error("slos[1].threshold", Violation::Zero)]);
        }

        #[test]
        fn 境界値_completion_の期限が0_なら_zero() {
            let mut spec = backlog();
            spec.slos[0] = raw::Slo::Completion { deadline: 0.0 };
            assert_eq!(errors(&spec), [error("slos[0].deadline", Violation::Zero)]);
        }

        #[test]
        fn 境界値_sweep_の点の数が0_なら_zero() {
            let mut spec = backlog();
            spec.scenarios[0].faults[0].at = raw::FaultTime::Sweep { points: 0 };
            assert_eq!(
                errors(&spec),
                [error("scenarios[0].faults[0].at.points", Violation::Zero)]
            );
        }
    }

    mod 零に意味がある項目の_0_を受け入れる {
        use slo_model::unvalidated as raw;
        use slo_model::{Fault, Load};

        use super::errors;
        use crate::specs::{backlog, open, scenario};

        #[test]
        fn 境界値_open_の複製の遅れとfailoverと割合と障害の時刻が0_なら_ok() {
            let mut spec = open();
            spec.stage.delivery.ack = raw::AckOrder::AfterEffect { effect_at: 0.0 };
            spec.stage.store.nodes = raw::StoreNodes::Standby {
                replication: raw::Replication::Async { lag: 0.0 },
                failover: 0.0,
            };
            spec.slos = vec![raw::Slo::Latency {
                threshold: 0.3,
                objective: 0.0,
            }];
            spec.scenarios = vec![scenario(Load::Normal, &[(Fault::ProcessorCrash, 0.0)])];
            assert_eq!(errors(&spec), []);
        }

        #[test]
        fn 境界値_backlog_の開始時刻と障害の上限が0_なら_ok() {
            let mut spec = backlog();
            spec.workload = raw::Workload::Backlog {
                items: 1_000,
                start: 0.0,
            };
            spec.faults = raw::FaultBounds {
                processor_crashes: 0,
                store_failures: 0,
            };
            spec.scenarios = vec![scenario(Load::Backlog, &[])];
            assert_eq!(errors(&spec), []);
        }
    }

    mod ピークの負荷は通常の負荷以上である {
        use slo_model::Violation;
        use slo_model::unvalidated as raw;

        use super::{error, errors};
        use crate::specs::open;

        fn with_peak(peak: f64) -> raw::Spec {
            raw::Spec {
                workload: raw::Workload::Open {
                    normal: 200.0,
                    peak,
                },
                ..open()
            }
        }

        #[test]
        fn 境界値_通常と同じピーク_なら_ok() {
            assert_eq!(errors(&with_peak(200.0)), []);
        }

        #[test]
        fn 境界値_通常より僅かに小さいピーク_なら_peak_below_normal() {
            assert_eq!(
                errors(&with_peak(200.0_f64.next_down())),
                [error("workload.peak", Violation::PeakBelowNormal)]
            );
        }
    }

    mod workload_のもとで意味を持たない項目を拒否する {
        use slo_model::unvalidated as raw;
        use slo_model::{Fault, Load, Violation};

        use super::{error, errors};
        use crate::specs::{backlog, open, scenario};

        #[test]
        fn デシジョンテーブル_負荷とworkloadの組_なら_open_は通常とピークだけ_backlog_は全量だけ() {
            for (load, open_accepts) in [
                (Load::Normal, true),
                (Load::Peak, true),
                (Load::Backlog, false),
            ] {
                let mismatch = [error("scenarios[0].load", Violation::WorkloadMismatch)];
                let expected = |accepts| if accepts { &[][..] } else { &mismatch[..] };
                let scenarios = vec![scenario(load, &[])];
                let in_open = raw::Spec {
                    scenarios: scenarios.clone(),
                    ..open()
                };
                let in_backlog = raw::Spec {
                    scenarios,
                    ..backlog()
                };
                assert_eq!(errors(&in_open), expected(open_accepts), "{load:?}");
                assert_eq!(errors(&in_backlog), expected(!open_accepts), "{load:?}");
            }
        }

        #[test]
        fn デシジョンテーブル_sloとworkloadの組_なら_availability_はopenだけ_completion_はbacklogだけ()
         {
            let availability = raw::Slo::Availability {
                objective: 0.9995,
                window: 60.0,
            };
            let latency = raw::Slo::Latency {
                threshold: 0.3,
                objective: 0.99,
            };
            let completion = raw::Slo::Completion { deadline: 60.0 };
            for (slo, open_accepts, backlog_accepts) in [
                (availability, true, false),
                (latency, true, true),
                (completion, false, true),
            ] {
                let mismatch = [error("slos[0]", Violation::WorkloadMismatch)];
                let expected = |accepts| if accepts { &[][..] } else { &mismatch[..] };
                let in_open = raw::Spec {
                    slos: vec![slo],
                    ..open()
                };
                let in_backlog = raw::Spec {
                    slos: vec![slo],
                    ..backlog()
                };
                assert_eq!(errors(&in_open), expected(open_accepts), "{slo:?}");
                assert_eq!(errors(&in_backlog), expected(backlog_accepts), "{slo:?}");
            }
        }

        #[test]
        fn デシジョンテーブル_open_の場面のsweep_なら_workload_mismatch() {
            let mut spec = open();
            spec.scenarios[1].faults[0].at = raw::FaultTime::Sweep { points: 8 };
            assert_eq!(
                errors(&spec),
                [error(
                    "scenarios[1].faults[0].at",
                    Violation::WorkloadMismatch
                )]
            );
        }

        #[test]
        fn デシジョンテーブル_backlog_の場面の時刻の指定_なら_ok() {
            let mut spec = backlog();
            spec.scenarios = vec![scenario(Load::Backlog, &[(Fault::ProcessorCrash, 5_000.0)])];
            assert_eq!(errors(&spec), []);
        }
    }

    mod 場面の障害は種類ごとに_fault_bounds_を超えない {
        use slo_model::unvalidated as raw;
        use slo_model::{Fault, Load, Violation};

        use super::{error, errors};
        use crate::specs::{open, scenario};

        const CRASH: (Fault, f64) = (Fault::ProcessorCrash, 60.0);
        const STORE: (Fault, f64) = (Fault::StoreFailure, 60.0);

        /// 処理役の停止は 2 回まで、Store の障害は 1 回まで。
        fn with_scenarios(scenarios: Vec<raw::Scenario>) -> raw::Spec {
            raw::Spec {
                faults: raw::FaultBounds {
                    processor_crashes: 2,
                    store_failures: 1,
                },
                scenarios,
                ..open()
            }
        }

        #[test]
        fn 境界値_どちらの障害も上限と同じ回数_なら_ok() {
            let spec = with_scenarios(vec![scenario(Load::Normal, &[CRASH, STORE, CRASH])]);
            assert_eq!(errors(&spec), []);
        }

        #[test]
        fn 境界値_処理役の停止が上限より1回多い_なら_その場面の処理役の停止が超過() {
            let spec = with_scenarios(vec![
                scenario(Load::Normal, &[]),
                scenario(Load::Normal, &[CRASH, CRASH, CRASH]),
            ]);
            assert_eq!(
                errors(&spec),
                [error(
                    "scenarios[1].faults",
                    Violation::FaultsExceedBounds(Fault::ProcessorCrash)
                )]
            );
        }

        #[test]
        fn 境界値_store_の障害が上限より1回多い_なら_その場面のstoreの障害が超過() {
            let spec = with_scenarios(vec![scenario(Load::Normal, &[STORE, STORE])]);
            assert_eq!(
                errors(&spec),
                [error(
                    "scenarios[0].faults",
                    Violation::FaultsExceedBounds(Fault::StoreFailure)
                )]
            );
        }

        #[test]
        fn 同値分割_全場面を合わせると上限を超える回数_なら_ok() {
            let spec = with_scenarios(vec![
                scenario(Load::Normal, &[CRASH, CRASH, STORE]),
                scenario(Load::Peak, &[CRASH, CRASH, STORE]),
            ]);
            assert_eq!(errors(&spec), []);
        }
    }

    mod slo_があれば場面が_1_つ以上要る {
        use slo_model::Violation;
        use slo_model::unvalidated as raw;

        use super::{error, errors};
        use crate::specs::open;

        #[test]
        fn デシジョンテーブル_slo_があり場面がない_なら_no_scenario() {
            let spec = raw::Spec {
                scenarios: Vec::new(),
                ..open()
            };
            assert_eq!(errors(&spec), [error("scenarios", Violation::NoScenario)]);
        }

        #[test]
        fn デシジョンテーブル_slo_も場面もない_なら_ok() {
            let spec = raw::Spec {
                slos: Vec::new(),
                scenarios: Vec::new(),
                ..open()
            };
            assert_eq!(errors(&spec), []);
        }

        #[test]
        fn デシジョンテーブル_slo_がなく場面がある_なら_ok() {
            let spec = raw::Spec {
                slos: Vec::new(),
                ..open()
            };
            assert_eq!(errors(&spec), []);
        }
    }

    mod 誤りが複数あればすべてを場所つきで返す {
        use slo_model::unvalidated as raw;
        use slo_model::{Fault, Load, OutOfRange, Violation};

        use super::{error, errors};
        use crate::specs::{open, scenario};

        #[test]
        fn 同値分割_互いに関係のない6つの誤り_なら_木の順に6つとも返す() {
            let mut spec = open();
            spec.stage.delivery.max_attempts = 0;
            spec.stage.pool.replicas = 0;
            spec.workload = raw::Workload::Open {
                normal: 450.0,
                peak: 200.0,
            };
            spec.slos[1] = raw::Slo::Latency {
                threshold: 0.3,
                objective: 99.0,
            };
            spec.scenarios[2] = scenario(
                Load::Backlog,
                &[(Fault::StoreFailure, -1.0), (Fault::ProcessorCrash, 80.0)],
            );
            assert_eq!(
                errors(&spec),
                [
                    error(
                        "stage.delivery.max_attempts",
                        Violation::Value(OutOfRange::Attempts)
                    ),
                    error("stage.pool.replicas", Violation::Zero),
                    error("workload.peak", Violation::PeakBelowNormal),
                    error("slos[1].objective", Violation::Value(OutOfRange::Ratio)),
                    error("scenarios[2].load", Violation::WorkloadMismatch),
                    error(
                        "scenarios[2].faults[0].at",
                        Violation::Value(OutOfRange::Seconds)
                    ),
                ]
            );
        }

        #[test]
        fn 同値分割_同じ配列の2つの要素にある誤り_なら_添字の順に両方返す() {
            let mut spec = open();
            spec.slos[0] = raw::Slo::Latency {
                threshold: 0.3,
                objective: 99.0,
            };
            spec.slos[1] = raw::Slo::Latency {
                threshold: 0.3,
                objective: -1.0,
            };
            assert_eq!(
                errors(&spec),
                [
                    error("slos[0].objective", Violation::Value(OutOfRange::Ratio)),
                    error("slos[1].objective", Violation::Value(OutOfRange::Ratio)),
                ]
            );
        }

        #[test]
        fn 同値分割_1つの項目にある2つの誤り_なら_両方を返す() {
            let mut spec = open();
            spec.slos[0] = raw::Slo::Completion { deadline: 0.0 };
            assert_eq!(
                errors(&spec),
                [
                    error("slos[0]", Violation::WorkloadMismatch),
                    error("slos[0].deadline", Violation::Zero),
                ]
            );
        }
    }
}
