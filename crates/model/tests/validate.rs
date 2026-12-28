#[cfg(test)]
mod property {
    use proptest::test_runner::{Config, RngSeed};

    /// 環境変数 `PROPTEST_RNG_SEED` と `PROPTEST_CASES` は、この設定より優先される。
    pub fn config() -> Config {
        Config {
            rng_seed: RngSeed::Fixed(20_261_225),
            failure_persistence: None,
            ..Config::default()
        }
    }
}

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
                    concurrency: 4.0,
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
                processor_crashes: 2.0,
                store_failures: 1.0,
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
            peak_share: None,
            faults_per_year: None,
            stage: raw::Stage {
                delivery: raw::Delivery {
                    max_attempts: 5.0,
                    redelivery: raw::Redelivery::Visibility { timeout: 120.0 },
                    ack: raw::AckOrder::BeforeEffect,
                },
                pool: raw::Pool {
                    replicas: 3.0,
                    concurrency: 1.0,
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
                items: 1_000.0,
                start: 1_800.0,
            },
            slos: vec![raw::Slo::Completion {
                deadline: 21_600.0,
                on_time: None,
            }],
            faults: raw::FaultBounds {
                processor_crashes: 1.0,
                store_failures: 0.0,
            },
            scenarios: vec![raw::Scenario {
                load: Load::Backlog,
                faults: vec![raw::TimedFault {
                    fault: Fault::ProcessorCrash,
                    at: raw::FaultTime::Sweep { points: 8.0 },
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
            peak_share: spec.peak_share().map(slo_model::Ratio::get),
            faults_per_year: spec.faults_per_year().map(|rates| raw::FaultsPerYear {
                processor_crashes: rates.of(Fault::ProcessorCrash).get(),
                store_failures: rates.of(Fault::StoreFailure).get(),
            }),
            stage: raw::Stage {
                delivery: raw::Delivery {
                    max_attempts: delivery.max_attempts().get().into(),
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
                    replicas: pool.replicas().get().into(),
                    concurrency: pool.concurrency().get().into(),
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
                    items: items.get().into(),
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
                    Slo::Completion { deadline, on_time } => raw::Slo::Completion {
                        deadline: deadline.get(),
                        on_time: on_time.map(slo_model::Ratio::get),
                    },
                })
                .collect(),
            faults: raw::FaultBounds {
                processor_crashes: spec.faults().processor_crashes().get().into(),
                store_failures: spec.faults().store_failures().get().into(),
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
                                    points: points.get().into(),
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
                        |spec| spec.stage.delivery.max_attempts = 11.0,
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
                        |spec| spec.stage.pool.replicas = 1_000_001.0,
                        "stage.pool.replicas",
                        OutOfRange::Count,
                    ),
                    (
                        |spec| spec.stage.pool.concurrency = 1_000_001.0,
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
                        |spec| spec.faults.processor_crashes = 1_000_001.0,
                        "faults.processor_crashes",
                        OutOfRange::Count,
                    ),
                    (
                        |spec| spec.faults.store_failures = 1_000_001.0,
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
                                items: 1_000_001.0,
                                start: 1_800.0,
                            };
                        },
                        "workload.items",
                        OutOfRange::Count,
                    ),
                    (
                        |spec| {
                            spec.workload = raw::Workload::Backlog {
                                items: 1_000.0,
                                start: -0.1,
                            };
                        },
                        "workload.start",
                        OutOfRange::Seconds,
                    ),
                    (
                        |spec| {
                            spec.slos[0] = raw::Slo::Completion {
                                deadline: -0.1,
                                on_time: None,
                            }
                        },
                        "slos[0].deadline",
                        OutOfRange::Seconds,
                    ),
                    (
                        |spec| {
                            spec.scenarios[0].faults[0].at = raw::FaultTime::Sweep {
                                points: 1_000_001.0,
                            };
                        },
                        "scenarios[0].faults[0].at.points",
                        OutOfRange::Count,
                    ),
                ],
            );
        }
    }

    mod 個数の項目は受理範囲にある整数だけを受け入れる {
        use proptest::prelude::*;
        use slo_model::unvalidated as raw;
        use slo_model::{Load, OutOfRange, Violation, validate};

        use super::{error, errors};
        use crate::property::config;
        use crate::specs::{backlog, open, read_back, scenario};

        struct Field {
            path: &'static str,
            out_of_range: OutOfRange,
            /// この項目だけを、渡した数にした構成。
            with: fn(f64) -> raw::Spec,
        }

        const ATTEMPTS: Field = Field {
            path: "stage.delivery.max_attempts",
            out_of_range: OutOfRange::Attempts,
            with: |number| {
                let mut spec = open();
                spec.stage.delivery.max_attempts = number;
                spec
            },
        };

        /// どれも、ほかの項目が既定のままなら、受理範囲の上限まで書ける。
        const COUNTS: [Field; 3] = [
            Field {
                path: "stage.pool.replicas",
                out_of_range: OutOfRange::Count,
                with: |number| {
                    let mut spec = open();
                    spec.stage.pool.replicas = number;
                    spec
                },
            },
            Field {
                path: "stage.pool.concurrency",
                out_of_range: OutOfRange::Count,
                with: |number| {
                    let mut spec = open();
                    spec.stage.pool.concurrency = number;
                    spec
                },
            },
            // 100 万個の Item を 5 回まで届けると 500 万回で、仕事量の上限の 600 万回に収まる (ADR-0038)。
            // 場面は、障害のない 1 つにする。
            Field {
                path: "workload.items",
                out_of_range: OutOfRange::Count,
                with: |number| raw::Spec {
                    workload: raw::Workload::Backlog {
                        items: number,
                        start: 1_800.0,
                    },
                    scenarios: vec![scenario(Load::Backlog, &[])],
                    ..backlog()
                },
            },
        ];

        /// 障害の回数の上限。型は 100 万まで受け入れるが、調べられる数の上限 (16) が先に効く (ADR-0059)。
        const BOUNDS: [Field; 2] = [
            Field {
                path: "faults.processor_crashes",
                out_of_range: OutOfRange::Count,
                with: |number| {
                    let mut spec = open();
                    spec.faults.processor_crashes = number;
                    spec.scenarios = vec![scenario(Load::Normal, &[])];
                    spec
                },
            },
            Field {
                path: "faults.store_failures",
                out_of_range: OutOfRange::Count,
                with: |number| {
                    let mut spec = open();
                    spec.faults.store_failures = number;
                    spec.scenarios = vec![scenario(Load::Normal, &[])];
                    spec
                },
            },
        ];

        /// `Sweep` の点の数。型は 100 万まで受け入れるが、試せる組の数の上限が先に効く (ADR-0038)。
        const POINTS: Field = Field {
            path: "scenarios[0].faults[0].at.points",
            out_of_range: OutOfRange::Count,
            with: |number| {
                let mut spec = backlog();
                spec.scenarios[0].faults[0].at = raw::FaultTime::Sweep { points: number };
                spec
            },
        };

        fn accepts(field: &Field, number: f64) {
            let spec = (field.with)(number);
            let valid = validate(&spec).expect(field.path);
            assert_eq!(read_back(&valid), spec);
        }

        fn rejects(field: &Field, number: f64) {
            assert_eq!(
                errors(&(field.with)(number)),
                [error(field.path, Violation::Value(field.out_of_range))],
                "{number}"
            );
        }

        fn every_field_rejects(number: f64) {
            rejects(&ATTEMPTS, number);
            rejects(&POINTS, number);
            for field in COUNTS.iter().chain(&BOUNDS) {
                rejects(field, number);
            }
        }

        #[test]
        fn 同値分割_負の整数_なら_out_of_range() {
            every_field_rejects(-1.0);
        }

        #[test]
        fn 同値分割_小数_なら_out_of_range() {
            every_field_rejects(2.5);
        }

        #[test]
        fn 同値分割_u32_に収まらない整数_なら_out_of_range() {
            // 下の 32 ビットだけを見ると 2 になる。
            every_field_rejects(4_294_967_298.0);
        }

        #[test]
        fn 同値分割_nan_なら_out_of_range() {
            every_field_rejects(f64::NAN);
        }

        #[test]
        fn 同値分割_正と負の無限大_なら_out_of_range() {
            every_field_rejects(f64::INFINITY);
            every_field_rejects(f64::NEG_INFINITY);
        }

        #[test]
        fn 境界値_count_の項目が1か1000000_なら_ok_で同じ個数が読める() {
            for field in &COUNTS {
                accepts(field, 1.0);
                accepts(field, 1_000_000.0);
            }
        }

        /// 障害の回数の上限は、0 回から 16 回まで書ける。17 回からは、型の範囲の中でも、多すぎると断る。
        /// 検査器の状態の数と、場面に書ける障害の数が、この数で増えるからである (ADR-0059)。
        #[test]
        fn 境界値_障害の回数の上限が0と16と17と1000000_なら_ok_と_ok_と多すぎると多すぎる() {
            for field in &BOUNDS {
                accepts(field, 0.0);
                accepts(field, 16.0);
                for number in [17.0, 1_000_000.0] {
                    assert_eq!(
                        errors(&(field.with)(number)),
                        [error(field.path, Violation::TooManyFaults)],
                        "{number}"
                    );
                }
                rejects(field, 1_000_001.0);
            }
        }

        /// SLO は 16 個まで書ける。シミュレーターは、成功のたびに、SLO を 1 つずつ見る (ADR-0059)。
        #[test]
        fn 境界値_slo_が16個と17個_なら_ok_と多すぎる() {
            let with = |slos: usize| {
                let mut spec = open();
                spec.slos = vec![
                    raw::Slo::Latency {
                        threshold: 0.3,
                        objective: 0.99,
                    };
                    slos
                ];
                spec.scenarios = vec![scenario(Load::Normal, &[])];
                spec
            };
            assert_eq!(errors(&with(16)), []);
            assert_eq!(errors(&with(17)), [error("slos", Violation::TooManySlos)]);
        }

        /// 点の数は、1 つの場面で試せる組の数の上限 (64) まで書ける。
        #[test]
        fn 境界値_sweep_の点の数が1か64_なら_ok_で同じ個数が読める() {
            accepts(&POINTS, 1.0);
            accepts(&POINTS, 64.0);
        }

        #[test]
        fn 境界値_count_の項目が0か1000000の隣の値_なら_out_of_range() {
            for field in COUNTS.iter().chain([&POINTS]) {
                rejects(field, 0.0_f64.next_down());
                rejects(field, 0.0_f64.next_up());
                rejects(field, 1_000_000.0_f64.next_down());
                rejects(field, 1_000_000.0_f64.next_up());
                rejects(field, 1_000_001.0);
            }
        }

        #[test]
        fn 境界値_attempts_の項目が1か10_なら_ok_で同じ個数が読める() {
            accepts(&ATTEMPTS, 1.0);
            accepts(&ATTEMPTS, 10.0);
        }

        #[test]
        fn 境界値_attempts_の項目が1か10の隣の値_なら_out_of_range() {
            rejects(&ATTEMPTS, 0.0);
            rejects(&ATTEMPTS, 1.0_f64.next_down());
            rejects(&ATTEMPTS, 1.0_f64.next_up());
            rejects(&ATTEMPTS, 10.0_f64.next_down());
            rejects(&ATTEMPTS, 10.0_f64.next_up());
            rejects(&ATTEMPTS, 11.0);
        }

        #[test]
        fn 境界値_負の0_なら_0_と同じ扱い() {
            let mut spec = open();
            spec.stage.pool.replicas = -0.0;
            spec.faults.store_failures = -0.0;
            spec.scenarios = vec![scenario(Load::Normal, &[])];
            assert_eq!(
                errors(&spec),
                [error("stage.pool.replicas", Violation::Zero)]
            );
        }

        fn not_whole() -> impl Strategy<Value = f64> {
            let near_the_range = (-10.0..1_000_010.0).boxed();
            prop_oneof![near_the_range, any::<f64>()]
                .prop_filter("整数", |number| number.fract() != 0.0)
        }

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_受理範囲の中の任意の整数_なら_ok_で同じ個数が読める(attempts in 1..=10_u32, count in 1..=1_000_000_u32) {
                accepts(&ATTEMPTS, attempts.into());
                for field in &COUNTS {
                    accepts(field, count.into());
                }
            }

            #[test]
            fn 性質_整数でない任意の数_なら_out_of_range(number in not_whole()) {
                every_field_rejects(number);
            }

            #[test]
            fn 性質_受理範囲の外の任意の整数_なら_out_of_range(
                number in prop_oneof![
                    (1..=u32::MAX).prop_map(|number| -f64::from(number)),
                    (1_000_001..=u32::MAX).prop_map(f64::from),
                    (4_294_967_296.0..=f64::MAX).prop_map(f64::trunc),
                ]
            ) {
                every_field_rejects(number);
            }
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
            spec.stage.pool.replicas = 0.0;
            assert_eq!(
                errors(&spec),
                [error("stage.pool.replicas", Violation::Zero)]
            );
        }

        #[test]
        fn 境界値_同時処理数が0_なら_zero() {
            let mut spec = open();
            spec.stage.pool.concurrency = 0.0;
            assert_eq!(
                errors(&spec),
                [error("stage.pool.concurrency", Violation::Zero)]
            );
        }

        #[test]
        fn 境界値_item_の数が0_なら_zero() {
            let mut spec = backlog();
            spec.workload = raw::Workload::Backlog {
                items: 0.0,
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
            spec.slos[0] = raw::Slo::Completion {
                deadline: 0.0,
                on_time: None,
            };
            assert_eq!(errors(&spec), [error("slos[0].deadline", Violation::Zero)]);
        }

        #[test]
        fn 境界値_sweep_の点の数が0_なら_zero() {
            let mut spec = backlog();
            spec.scenarios[0].faults[0].at = raw::FaultTime::Sweep { points: 0.0 };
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
                items: 1_000.0,
                start: 0.0,
            };
            spec.faults = raw::FaultBounds {
                processor_crashes: 0.0,
                store_failures: 0.0,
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
            let completion = raw::Slo::Completion {
                deadline: 60.0,
                on_time: None,
            };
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
            spec.scenarios[1].faults[0].at = raw::FaultTime::Sweep { points: 8.0 };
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

    mod 障害の頻度は_1_年あたり_0_以上_1000000_以下である {
        use slo_model::unvalidated as raw;
        use slo_model::{Fault, OutOfRange, Violation, validate};

        use super::{error, errors};
        use crate::specs::{backlog, open, read_back};

        fn rates(processor_crashes: f64, store_failures: f64) -> Option<raw::FaultsPerYear> {
            Some(raw::FaultsPerYear {
                processor_crashes,
                store_failures,
            })
        }

        #[test]
        fn 同値分割_停止が年に12回で_store_の障害が年に0_5回_なら_getter_で同じ値が読める() {
            let spec = raw::Spec {
                faults_per_year: rates(12.0, 0.5),
                ..open()
            };
            let valid = validate(&spec).expect("規則を満たす");
            let read = valid.faults_per_year().expect("頻度を書いた");
            assert_eq!(read.of(Fault::ProcessorCrash).get(), 12.0);
            assert_eq!(read.of(Fault::StoreFailure).get(), 0.5);
            assert_eq!(read_back(&valid), spec);
        }

        #[test]
        fn 同値分割_頻度を書かない_なら_getter_は_none() {
            let valid = validate(&open()).expect("規則を満たす");
            assert_eq!(valid.faults_per_year(), None);
        }

        #[test]
        fn 境界値_どちらも0と1000000_なら_受け入れる() {
            for value in [0.0, 1_000_000.0] {
                let spec = raw::Spec {
                    faults_per_year: rates(value, value),
                    ..open()
                };
                assert_eq!(errors(&spec), [], "{value}");
            }
        }

        #[test]
        fn デシジョンテーブル_停止が負で_store_の障害が1000000を超える_なら_それぞれの場所で_per_year_の範囲の外()
         {
            let spec = raw::Spec {
                faults_per_year: rates(-0.1, 1_000_000.1),
                ..open()
            };
            let out_of_range = Violation::Value(OutOfRange::PerYear);
            assert_eq!(
                errors(&spec),
                [
                    error("faults_per_year.processor_crashes", out_of_range),
                    error("faults_per_year.store_failures", out_of_range),
                ]
            );
        }

        /// 頻度は、全量が始めにある workload にも書ける。期限に間に合う割合の見積もりに使う (ADR-0048)。
        #[test]
        fn 同値分割_backlog_に頻度を書く_なら_受け入れて_getter_で同じ値が読める() {
            let with = raw::Spec {
                faults_per_year: rates(1.0, 0.5),
                ..backlog()
            };
            let valid = validate(&with).expect("規則を満たす");
            assert_eq!(read_back(&valid), with);
        }

        #[test]
        fn 同値分割_backlog_に範囲の外の頻度を書く_なら_その場所で_per_year_の範囲の外() {
            let spec = raw::Spec {
                faults_per_year: rates(-1.0, 1.0),
                ..backlog()
            };
            assert_eq!(
                errors(&spec),
                [error(
                    "faults_per_year.processor_crashes",
                    Violation::Value(OutOfRange::PerYear)
                )]
            );
        }
    }

    mod ピークが占める時間の割合は_0_以上_1_以下で_到着が続く_workload_にだけ書ける {
        use slo_model::unvalidated as raw;
        use slo_model::{OutOfRange, Violation, validate};

        use super::{error, errors};
        use crate::specs::{backlog, open, read_back};

        fn with(peak_share: Option<f64>) -> raw::Spec {
            raw::Spec {
                peak_share,
                ..open()
            }
        }

        #[test]
        fn デシジョンテーブル_割合を書かない_0_25と書く_なら_none_と_0_25で_getter_で同じ値が読める()
         {
            for peak_share in [None, Some(0.25)] {
                let valid = validate(&with(peak_share)).expect("規則を満たす");
                assert_eq!(valid.peak_share().map(slo_model::Ratio::get), peak_share);
                assert_eq!(read_back(&valid), with(peak_share));
            }
        }

        #[test]
        fn 境界値_割合が0と1_なら_受け入れる() {
            for peak_share in [0.0, 1.0] {
                assert_eq!(errors(&with(Some(peak_share))), [], "{peak_share}");
            }
        }

        #[test]
        fn 境界値_割合が0より僅かに小さい_1より僅かに大きい_百分率の25_なら_ratio_の範囲の外() {
            for peak_share in [-f64::MIN_POSITIVE, 1.0_f64.next_up(), 25.0] {
                assert_eq!(
                    errors(&with(Some(peak_share))),
                    [error("peak_share", Violation::Value(OutOfRange::Ratio))],
                    "{peak_share}"
                );
            }
        }

        /// 全量が始めにある workload には、通常もピークもない。
        #[test]
        fn デシジョンテーブル_backlog_に割合を書く_範囲の外の割合を書く_なら_workload_mismatch_と_両方の誤り()
         {
            let on = |peak_share| raw::Spec {
                peak_share: Some(peak_share),
                ..backlog()
            };
            assert_eq!(
                errors(&on(0.25)),
                [error("peak_share", Violation::WorkloadMismatch)]
            );
            assert_eq!(
                errors(&on(2.0)),
                [
                    error("peak_share", Violation::WorkloadMismatch),
                    error("peak_share", Violation::Value(OutOfRange::Ratio)),
                ]
            );
        }
    }

    mod completion_の間に合う割合の目標は_0_以上_1_以下である {
        use slo_model::unvalidated as raw;
        use slo_model::{OutOfRange, Slo, Violation, validate};

        use super::{error, errors};
        use crate::specs::{backlog, read_back};

        fn with(on_time: Option<f64>) -> raw::Spec {
            let mut spec = backlog();
            spec.slos = vec![raw::Slo::Completion {
                deadline: 21_600.0,
                on_time,
            }];
            spec
        }

        #[test]
        fn デシジョンテーブル_目標を書かない_0_99と書く_なら_none_と_0_99で_getter_で同じ値が読める()
         {
            for on_time in [None, Some(0.99)] {
                let valid = validate(&with(on_time)).expect("規則を満たす");
                let [Slo::Completion { on_time: read, .. }] = valid.slos() else {
                    panic!("Completion が 1 つある");
                };
                assert_eq!(read.map(slo_model::Ratio::get), on_time);
                assert_eq!(read_back(&valid), with(on_time));
            }
        }

        #[test]
        fn 境界値_目標が0と1_なら_受け入れる() {
            for on_time in [0.0, 1.0] {
                assert_eq!(errors(&with(Some(on_time))), [], "{on_time}");
            }
        }

        #[test]
        fn 境界値_目標が0より僅かに小さい_1より僅かに大きい_百分率の99_なら_その場所で_ratio_の範囲の外()
         {
            for on_time in [-f64::MIN_POSITIVE, 1.0_f64.next_up(), 99.0] {
                assert_eq!(
                    errors(&with(Some(on_time))),
                    [error(
                        "slos[0].on_time",
                        Violation::Value(OutOfRange::Ratio)
                    )],
                    "{on_time}"
                );
            }
        }
    }

    mod 場面の障害は種類ごとに_fault_bounds_を超えない {
        use slo_model::unvalidated as raw;
        use slo_model::{Fault, Load, OutOfRange, Violation};

        use super::{error, errors};
        use crate::specs::{open, scenario};

        const CRASH: (Fault, f64) = (Fault::ProcessorCrash, 60.0);
        const STORE: (Fault, f64) = (Fault::StoreFailure, 60.0);

        /// 処理役の停止は 2 回まで、Store の障害は 1 回まで。
        fn with_scenarios(scenarios: Vec<raw::Scenario>) -> raw::Spec {
            raw::Spec {
                faults: raw::FaultBounds {
                    processor_crashes: 2.0,
                    store_failures: 1.0,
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

        #[test]
        fn 同値分割_上限が受理範囲の外_なら_上限の誤りだけを返し回数と比べない() {
            for limit in [-1.0, 0.5, f64::NAN] {
                let mut spec = with_scenarios(vec![scenario(Load::Normal, &[CRASH, STORE])]);
                spec.faults.processor_crashes = limit;
                assert_eq!(
                    errors(&spec),
                    [error(
                        "faults.processor_crashes",
                        Violation::Value(OutOfRange::Count)
                    )],
                    "{limit}"
                );
            }
        }

        #[test]
        fn デシジョンテーブル_片方の上限が受理範囲の外で_もう片方の障害が超過_なら_両方返す() {
            let mut spec = with_scenarios(vec![scenario(Load::Normal, &[CRASH, STORE, STORE])]);
            spec.faults.processor_crashes = -1.0;
            assert_eq!(
                errors(&spec),
                [
                    error(
                        "faults.processor_crashes",
                        Violation::Value(OutOfRange::Count)
                    ),
                    error(
                        "scenarios[0].faults",
                        Violation::FaultsExceedBounds(Fault::StoreFailure)
                    ),
                ]
            );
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
            spec.stage.delivery.max_attempts = 0.0;
            spec.stage.pool.replicas = 0.0;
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
            spec.slos[0] = raw::Slo::Completion {
                deadline: 0.0,
                on_time: None,
            };
            assert_eq!(
                errors(&spec),
                [
                    error("slos[0]", Violation::WorkloadMismatch),
                    error("slos[0].deadline", Violation::Zero),
                ]
            );
        }

        #[test]
        fn 同値分割_小数の個数と関係のない誤り_なら_両方を返す() {
            let mut spec = open();
            spec.stage.pool.replicas = 2.5;
            spec.slos[1] = raw::Slo::Latency {
                threshold: 0.0,
                objective: 0.99,
            };
            assert_eq!(
                errors(&spec),
                [
                    error("stage.pool.replicas", Violation::Value(OutOfRange::Count)),
                    error("slos[1].threshold", Violation::Zero),
                ]
            );
        }
    }

    mod 走らせる仕事量が上限を超える構成を拒否する {
        use slo_model::unvalidated as raw;
        use slo_model::{Fault, Load, Violation};

        use super::{error, errors};
        use crate::specs::{backlog, open, scenario};

        fn sweep(points: f64) -> raw::TimedFault {
            raw::TimedFault {
                fault: Fault::ProcessorCrash,
                at: raw::FaultTime::Sweep { points },
            }
        }

        fn swept(faults: &[raw::TimedFault]) -> raw::Scenario {
            raw::Scenario {
                load: Load::Backlog,
                faults: faults.to_vec(),
            }
        }

        /// 停止を 3 回まで書ける、既定の batch。
        fn batch(items: f64, scenarios: Vec<raw::Scenario>) -> raw::Spec {
            let mut spec = backlog();
            spec.workload = raw::Workload::Backlog {
                items,
                start: 1_800.0,
            };
            spec.faults.processor_crashes = 3.0;
            spec.scenarios = scenarios;
            spec
        }

        #[test]
        fn 境界値_場面が8個と9個_なら_ok_と_too_many_scenarios() {
            let scenes = |count| {
                let mut spec = open();
                spec.scenarios = vec![scenario(Load::Normal, &[]); count];
                spec
            };
            assert_eq!(errors(&scenes(8)), []);
            assert_eq!(
                errors(&scenes(9)),
                [error("scenarios", Violation::TooManyScenarios)]
            );
        }

        #[test]
        fn 境界値_1つの場面の_sweep_が64点と65点_なら_ok_と_too_many_sweep_runs() {
            assert_eq!(errors(&batch(10.0, vec![swept(&[sweep(64.0)])])), []);
            assert_eq!(
                errors(&batch(10.0, vec![swept(&[sweep(65.0)])])),
                [error("scenarios[0].faults", Violation::TooManySweepRuns)]
            );
        }

        /// 組の数は、点の数の積である。時刻を固定した障害は、組を増やさない。
        #[test]
        fn 境界値_sweep_が8点と8点と_8点と9点_なら_ok_と_その場面だけ_too_many_sweep_runs() {
            let fixed = raw::TimedFault {
                fault: Fault::ProcessorCrash,
                at: raw::FaultTime::At(2_000.0),
            };
            let scenarios = vec![
                swept(&[sweep(8.0), sweep(8.0), fixed]),
                swept(&[sweep(8.0), sweep(9.0)]),
            ];
            assert_eq!(
                errors(&batch(10.0, scenarios)),
                [error("scenarios[1].faults", Violation::TooManySweepRuns)]
            );
        }

        /// 1 回の実行は、Item の数 × 5 回 + 処理役 3 台を届ける。障害のない場面と 8 点の `Sweep` で 9 回走る。
        /// 9 × (133,332 × 5 + 3) = 5,999,967 回で、600 万回以下である。133,333 個なら 6,000,012 回になる。
        #[test]
        fn 境界値_既定の2場面で_item_が133332個と133333個_なら_ok_と_too_much_work() {
            let default_scenes = || vec![swept(&[]), swept(&[sweep(8.0)])];
            assert_eq!(errors(&batch(133_332.0, default_scenes())), []);
            assert_eq!(
                errors(&batch(133_333.0, default_scenes())),
                [error("scenarios", Violation::TooMuchWork)]
            );
        }

        /// 場面 1 つで、100 万個を 5 回届けると 5,000,003 回。6 回なら 6,000,003 回になる。
        #[test]
        fn 境界値_届ける回数が5回と6回_なら_ok_と_too_much_work() {
            let with_attempts = |max_attempts| {
                let mut spec = batch(1_000_000.0, vec![swept(&[])]);
                spec.stage.delivery.max_attempts = max_attempts;
                spec
            };
            assert_eq!(errors(&with_attempts(5.0)), []);
            assert_eq!(
                errors(&with_attempts(6.0)),
                [error("scenarios", Violation::TooMuchWork)]
            );
        }

        /// 処理役の数も数える。場面 2 つで、50 万個を 5 回届け、処理役が 50 万台なら、ちょうど 600 万回になる。
        #[test]
        fn 境界値_処理役が50万台と50万1台_なら_ok_と_too_much_work() {
            let with_workers = |replicas| {
                let mut spec = batch(500_000.0, vec![swept(&[]), swept(&[])]);
                spec.stage.pool.replicas = replicas;
                spec
            };
            assert_eq!(errors(&with_workers(500_000.0)), []);
            assert_eq!(
                errors(&with_workers(500_001.0)),
                [error("scenarios", Violation::TooMuchWork)]
            );
        }

        /// 場面の数だけ走る。100 万個を 5 回届ける構成は、場面 1 つなら通り、2 つなら断る。
        #[test]
        fn 境界値_場面が1つと2つ_なら_ok_と_too_much_work() {
            assert_eq!(errors(&batch(1_000_000.0, vec![swept(&[])])), []);
            assert_eq!(
                errors(&batch(1_000_000.0, vec![swept(&[]), swept(&[])])),
                [error("scenarios", Violation::TooMuchWork)]
            );
        }

        /// 到着が続く構成は、実行を途中で止められるので、ここでは断らない。
        #[test]
        fn 同値分割_到着が続く構成で届ける回数と処理役が上限_なら_ok() {
            let mut spec = open();
            spec.stage.delivery.max_attempts = 10.0;
            spec.stage.pool.replicas = 1_000_000.0;
            spec.scenarios = vec![scenario(Load::Normal, &[]); 8];
            assert_eq!(errors(&spec), []);
        }

        /// 数えるのに使う項目が受理範囲の外なら、その誤りだけを返す。
        #[test]
        fn デシジョンテーブル_item_の数と_sweep_の点の数が受理範囲の外_なら_その誤りだけを返し仕事量とは比べない()
         {
            use slo_model::OutOfRange;
            let out_of_range = Violation::Value(OutOfRange::Count);
            assert_eq!(
                errors(&batch(1_000_001.0, vec![swept(&[sweep(8.0)])])),
                [error("workload.items", out_of_range)]
            );
            assert_eq!(
                errors(&batch(10.0, vec![swept(&[sweep(1_000_001.0)])])),
                [error("scenarios[0].faults[0].at.points", out_of_range)]
            );
        }

        #[test]
        fn 同値分割_場面が9個で_sweep_が65点で_item_も多い_なら_3つの誤りをすべて返す() {
            let mut scenarios = vec![swept(&[]); 8];
            scenarios.push(swept(&[sweep(65.0)]));
            assert_eq!(
                errors(&batch(100_000.0, scenarios)),
                [
                    error("scenarios", Violation::TooManyScenarios),
                    error("scenarios", Violation::TooMuchWork),
                    error("scenarios[8].faults", Violation::TooManySweepRuns),
                ]
            );
        }
    }
}
