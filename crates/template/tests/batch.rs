#[cfg(test)]
mod records_new {
    mod 一以上の整数だけを受け入れる {
        use slo_template::{Records, ZeroRecords};

        #[test]
        fn 境界値_0_なら_zero_records() {
            assert_eq!(Records::try_new(0), Err(ZeroRecords));
        }

        #[test]
        fn 境界値_1_なら_ok() {
            assert_eq!(Records::try_new(1).map(Records::get), Ok(1));
        }

        #[test]
        fn 境界値_u32の最大値_なら_ok() {
            assert_eq!(Records::try_new(u32::MAX).map(Records::get), Ok(u32::MAX));
        }
    }
}

#[cfg(test)]
mod batch {
    use slo_model::{Attempts, Count, Rate, Seconds, Spec, Workload};
    use slo_template::{BatchInput, Records};

    /// 120 万件を Worker 3 台が処理する。1 台の担当分は 40 万件。00:30 に始まり、期限は 06:00。
    fn input() -> BatchInput {
        BatchInput {
            records: records(1_200_000),
            workers: count(3),
            records_per_second: Rate::try_new(25.0).unwrap(),
            checkpoint_interval: Some(records(1_000)),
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
        }
    }

    fn records(value: u32) -> Records {
        Records::try_new(value).unwrap()
    }

    fn count(value: u32) -> Count {
        Count::try_new(value).unwrap()
    }

    fn seconds(value: f64) -> Seconds {
        Seconds::try_new(value).unwrap()
    }

    fn items(spec: &Spec) -> u32 {
        match spec.workload() {
            Workload::Backlog { items, .. } => items.get(),
            Workload::Open { .. } => panic!("batch は Backlog を作る"),
        }
    }

    mod 利用者の言葉を_backlog_の_spec_に写す {
        use slo_model::unvalidated as raw;
        use slo_model::{Fault, Load, Rate, validate};
        use slo_template::{BatchInput, batch};

        use super::{input, records, seconds};

        fn expected(items: f64, service: f64, visibility_timeout: f64) -> raw::Spec {
            raw::Spec {
                peak_share: None,
                faults_per_year: None,
                stage: raw::Stage {
                    delivery: raw::Delivery {
                        max_attempts: 5.0,
                        redelivery: raw::Redelivery::Visibility {
                            timeout: visibility_timeout,
                        },
                        ack: raw::AckOrder::AfterEffect { effect_at: 0.0 },
                    },
                    pool: raw::Pool {
                        replicas: 3.0,
                        concurrency: 1.0,
                        service: raw::ServiceTime::Fixed(service),
                    },
                    store: raw::Store {
                        nodes: raw::StoreNodes::Standby {
                            replication: raw::Replication::Sync,
                            failover: 0.0,
                        },
                        idempotent_effect: true,
                    },
                },
                workload: raw::Workload::Backlog {
                    items,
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
                scenarios: vec![
                    raw::Scenario {
                        load: Load::Backlog,
                        faults: Vec::new(),
                    },
                    raw::Scenario {
                        load: Load::Backlog,
                        faults: vec![raw::TimedFault {
                            fault: Fault::ProcessorCrash,
                            at: raw::FaultTime::Sweep { points: 8.0 },
                        }],
                    },
                ],
            }
        }

        /// 1 台の担当分の 40 万件を、1,000 件ずつ 400 個に分ける。3 台で 1,200 個。毎秒 25 件なので、Item 1 つは 40 秒である。
        #[test]
        fn 同値分割_1000件ごとのcheckpoint_なら_1200個のitemと2場面を持つ() {
            let spec = batch(input()).expect("規則を満たす");
            assert_eq!(Ok(spec), validate(&expected(1_200.0, 40.0, 120.0)));
        }

        /// 間隔が担当分を割り切らなければ、端数を Item に均して入れる。仕事の量は、全量のままである (ADR-0058)。
        /// 担当分は 40 万件。間隔が 30 万件なら、1 台に 1 個で、40 万件ずつ。16,000 秒である。
        /// 間隔が 15 万件なら、1 台に 2 個で、20 万件ずつ。8,000 秒である。3 個には分けない。13 万 3 千件は、間隔より小さい。
        #[test]
        fn デシジョンテーブル_担当分を割り切らない間隔が30万件と15万件_なら_3個で16000秒と6個で8000秒()
         {
            for (interval, items, service) in [(300_000, 3.0, 16_000.0), (150_000, 6.0, 8_000.0)] {
                let spec = batch(BatchInput {
                    checkpoint_interval: Some(records(interval)),
                    ..input()
                })
                .expect("規則を満たす");
                let visibility = 1.1 * service;
                assert_eq!(
                    Ok(spec),
                    validate(&expected(items, service, visibility)),
                    "{interval}"
                );
            }
        }

        /// 場面と上限を書いた入力は、書いたものを `Spec` に写す。Storage の障害を 300 秒に起こす 1 場面と、停止 2 回、Storage の障害 1 回の上限。
        #[test]
        fn 同値分割_場面と障害の回数の上限を書く_なら_書いた場面と上限の_spec() {
            let scenarios = vec![raw::Scenario {
                load: Load::Backlog,
                faults: vec![raw::TimedFault {
                    fault: Fault::StoreFailure,
                    at: raw::FaultTime::At(300.0),
                }],
            }];
            let faults = raw::FaultBounds {
                processor_crashes: 2.0,
                store_failures: 1.0,
            };
            let spec = batch(BatchInput {
                scenarios: Some(scenarios.clone()),
                faults: Some(faults),
                ..input()
            })
            .expect("規則を満たす");
            assert_eq!(
                Ok(spec),
                validate(&raw::Spec {
                    scenarios,
                    faults,
                    ..expected(1_200.0, 40.0, 120.0)
                })
            );
        }

        /// 場面の中身は、ほかの `Spec` と同じ検証が確かめる。到着する負荷の場面は、全量が始めにある構成では意味を持たない。
        #[test]
        fn 同値分割_通常の負荷の場面を書く_なら_場面の場所つきの_workload_mismatch() {
            let result = batch(BatchInput {
                scenarios: Some(vec![raw::Scenario {
                    load: Load::Normal,
                    faults: Vec::new(),
                }]),
                ..input()
            });
            let Err(slo_template::BatchError::InvalidSpec(errors)) = result else {
                panic!("検証が断る: {result:?}");
            };
            assert_eq!(
                errors
                    .iter()
                    .map(|error| (error.path.to_string(), error.violation))
                    .collect::<Vec<_>>(),
                [(
                    "scenarios[0].load".to_owned(),
                    slo_model::Violation::WorkloadMismatch
                )]
            );
        }

        #[test]
        fn 同値分割_checkpoint_なし_なら_担当分が1つのitemになりtimeoutはその1割増し() {
            let spec = batch(BatchInput {
                records: records(900_000),
                records_per_second: Rate::try_new(30.0).unwrap(),
                checkpoint_interval: None,
                ..input()
            })
            .expect("規則を満たす");
            assert_eq!(Ok(spec), validate(&expected(3.0, 10_000.0, 11_000.0)));
        }

        #[test]
        fn デシジョンテーブル_ack_を書き込みのあとにする_前にする_なら_処理の始めに書き込む_after_effect_と_before_effect()
         {
            let ack = |ack_before_write| {
                let spec = batch(BatchInput {
                    ack_before_write,
                    ..input()
                })
                .expect("規則を満たす");
                spec.stage().delivery().ack()
            };
            assert!(matches!(
                ack(false),
                slo_model::AckOrder::AfterEffect { effect_at } if effect_at.get() == 0.0
            ));
            assert_eq!(ack(true), slo_model::AckOrder::BeforeEffect);
        }

        /// 120 万件を 3 台、1,000 件ごと、毎秒 25 件。Item 1 つは 40 秒である。
        #[test]
        fn デシジョンテーブル_処理時間が一定_ばらつく_なら_40秒の_fixed_と平均40秒の_exponential() {
            let service = |varying_service| {
                let spec = batch(BatchInput {
                    varying_service,
                    ..input()
                })
                .expect("規則を満たす");
                spec.stage().pool().service()
            };
            assert!(matches!(
                service(false),
                slo_model::ServiceTime::Fixed(time) if time.get() == 40.0
            ));
            assert!(matches!(
                service(true),
                slo_model::ServiceTime::Exponential { mean } if mean.get() == 40.0
            ));
        }

        #[test]
        fn 同値分割_visibility_timeout_の指定_なら_指定した値を使う() {
            let spec = batch(BatchInput {
                visibility_timeout: Some(seconds(45.0)),
                ..input()
            })
            .expect("規則を満たす");
            assert_eq!(Ok(spec), validate(&expected(1_200.0, 40.0, 45.0)));
        }
    }

    mod item_の数は_worker_の数を下回らない {
        use proptest::prelude::*;
        use proptest::test_runner::RngSeed;
        use slo_template::{BatchInput, batch};

        use super::{count, input, items, records};

        /// 環境変数 `PROPTEST_RNG_SEED` と `PROPTEST_CASES` は、この設定より優先される。
        fn config() -> ProptestConfig {
            ProptestConfig {
                rng_seed: RngSeed::Fixed(20_261_225),
                failure_persistence: None,
                ..ProptestConfig::default()
            }
        }

        fn workers_share_and_interval() -> impl Strategy<Value = (u32, u32, u32)> {
            (1..=1_000_u32, 1..=1_000_u32)
                .prop_flat_map(|(workers, share)| (Just(workers), Just(share), 1..=share))
        }

        proptest! {
            #![proptest_config(config())]

            #[test]
            fn 性質_担当分以下の任意の間隔_なら_worker_の数の倍数で_仕事の量は全量のままで_item_は間隔以上でいちばん細かい(
                (workers, share, interval) in workers_share_and_interval(),
                rest in 0..1_000_u32,
            ) {
                let total = workers * share + rest % workers;
                let spec = batch(BatchInput {
                    records: records(total),
                    workers: count(workers),
                    checkpoint_interval: Some(records(interval)),
                    ..input()
                })
                .expect("担当分以下の間隔");
                let items = items(&spec);
                prop_assert!(items >= workers);
                prop_assert_eq!(items % workers, 0);
                // Item 1 つの件数。毎秒 25 件で処理する。
                let slo_model::ServiceTime::Fixed(service) = spec.stage().pool().service() else {
                    panic!("処理時間は一定");
                };
                let per_item = service.get() * 25.0;
                let worked = f64::from(items) * per_item;
                prop_assert!((worked - f64::from(total)).abs() <= 1e-9 * f64::from(total), "{worked}");
                // Item は間隔以上で、1 台の担当分をもう 1 つ多く分けると、間隔より小さくなる。
                let per_worker = f64::from(items / workers);
                let share = f64::from(total) / f64::from(workers);
                prop_assert!(per_item >= f64::from(interval) * (1.0 - 1e-12), "{per_item}");
                prop_assert!(share / (per_worker + 1.0) < f64::from(interval));
            }

            #[test]
            fn 性質_checkpoint_なしで任意の件数_なら_worker_の数と等しい(
                workers in 1..=1_000_u32,
                total in 1..=1_000_000_u32,
            ) {
                let spec = batch(BatchInput {
                    records: records(total),
                    workers: count(workers),
                    checkpoint_interval: None,
                    ..input()
                });
                prop_assert_eq!(items(&spec.expect("checkpoint なし")), workers);
            }
        }
    }

    mod checkpoint_の間隔は_worker_1_台の担当分を超えない {
        use slo_template::{BatchError, BatchInput, batch};

        use super::{count, input, items, records};

        fn with_interval(interval: u32) -> BatchInput {
            BatchInput {
                records: records(900),
                workers: count(3),
                checkpoint_interval: Some(records(interval)),
                ..input()
            }
        }

        #[test]
        fn 境界値_担当分と同じ間隔_なら_worker_の数と同じitem() {
            let spec = batch(with_interval(300)).expect("担当分と同じ間隔");
            assert_eq!(items(&spec), 3);
        }

        #[test]
        fn 境界値_担当分より1件多い間隔_なら_checkpoint_exceeds_share() {
            assert_eq!(
                batch(with_interval(301)),
                Err(BatchError::CheckpointExceedsShare)
            );
        }

        #[test]
        fn 境界値_割り切れない担当分を切り上げた間隔_なら_checkpoint_exceeds_share() {
            let input = BatchInput {
                records: records(899),
                ..with_interval(300)
            };
            assert_eq!(batch(input), Err(BatchError::CheckpointExceedsShare));
        }
    }

    mod worker_がいない入力を拒否する {
        use slo_template::{BatchError, BatchInput, batch};

        use super::{count, input};

        #[test]
        fn 境界値_worker_が0台_なら_no_workers() {
            let input = BatchInput {
                workers: count(0),
                checkpoint_interval: None,
                ..input()
            };
            assert_eq!(batch(input), Err(BatchError::NoWorkers));
        }
    }

    mod ほかの_spec_と同じ検証を通す {
        use slo_model::{OutOfRange, Violation};
        use slo_template::{BatchError, BatchInput, batch};

        use super::{input, records, seconds};

        #[test]
        fn 同値分割_100万個を超えるitemと期限0秒_なら_両方の誤りを返す() {
            let error = batch(BatchInput {
                records: records(3_000_003),
                checkpoint_interval: Some(records(1)),
                deadline: seconds(0.0),
                ..input()
            })
            .expect_err("規則を破っている");
            let BatchError::InvalidSpec(errors) = error else {
                panic!("InvalidSpec ではない: {error:?}");
            };
            let errors: Vec<_> = errors
                .into_iter()
                .map(|error| (error.path.to_string(), error.violation))
                .collect();
            assert_eq!(
                errors,
                [
                    (
                        "workload.items".to_owned(),
                        Violation::Value(OutOfRange::Count)
                    ),
                    ("slos[0].deadline".to_owned(), Violation::Zero),
                ]
            );
        }
    }
}

#[cfg(test)]
mod default_batch {
    mod 画面を開いた直後に出す_batch_の入力を返す {
        use slo_model::{Attempts, Count, Rate, Seconds};
        use slo_template::{BatchInput, Records, batch, batch_from_words, default_batch};

        /// `docs/design.md` の batch の表の構成。
        #[test]
        fn 同値分割_既定の入力_なら_100万件を3台が毎秒30件で処理する構成と同じ_spec() {
            let typed = batch(BatchInput {
                records: Records::try_new(1_000_000).unwrap(),
                workers: Count::try_new(3).unwrap(),
                records_per_second: Rate::try_new(30.0).unwrap(),
                checkpoint_interval: Some(Records::try_new(1_000).unwrap()),
                start: Seconds::try_new(1_800.0).unwrap(),
                deadline: Seconds::try_new(21_600.0).unwrap(),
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
            assert_eq!(batch_from_words(&default_batch()).ok(), typed.ok());
            assert!(batch_from_words(&default_batch()).is_ok());
        }
    }
}

#[cfg(test)]
mod batch_from_words {
    use slo_template::{BatchWords, default_batch};

    /// 既定より小さい構成。10 件を Worker 2 台が処理する。
    fn words() -> BatchWords {
        BatchWords {
            records: 10.0,
            checkpoint_interval: Some(5.0),
            workers: 2.0,
            ..default_batch()
        }
    }

    mod 読んだままの数を項目ごとに確かめ断った項目をすべて並べる {
        use slo_model::OutOfRange;
        use slo_template::BatchProblem::{NotRecords, Value};
        use slo_template::{BatchField, BatchWords, BatchWordsError, batch_from_words};

        use super::words;

        #[test]
        fn デシジョンテーブル_8つの項目がどれも範囲の外_なら_項目の順に8つの誤り() {
            let all_wrong = BatchWords {
                records: 0.0,
                workers: 1.5,
                records_per_second: -1.0,
                checkpoint_interval: Some(0.5),
                start: -1.0,
                deadline: f64::NAN,
                visibility_timeout: Some(-1.0),
                max_attempts: 11.0,
                idempotent_write: false,
                ack_before_write: false,
                varying_service: false,
                scenarios: None,
                faults: None,
                on_time: None,
                faults_per_year: None,
            };
            assert_eq!(
                batch_from_words(&all_wrong),
                Err(BatchWordsError::Fields(vec![
                    (BatchField::Records, NotRecords),
                    (BatchField::Workers, Value(OutOfRange::Count)),
                    (BatchField::RecordsPerSecond, Value(OutOfRange::Rate)),
                    (BatchField::CheckpointInterval, NotRecords),
                    (BatchField::Start, Value(OutOfRange::Seconds)),
                    (BatchField::Deadline, Value(OutOfRange::Seconds)),
                    (BatchField::VisibilityTimeout, Value(OutOfRange::Seconds)),
                    (BatchField::MaxAttempts, Value(OutOfRange::Attempts)),
                ]))
            );
        }

        #[test]
        fn 境界値_records_が_u32_の最大値とその1つ上_なら_ok_と_not_records() {
            let huge = |records| BatchWords {
                records,
                records_per_second: 10_000.0,
                checkpoint_interval: None,
                ..words()
            };
            assert!(batch_from_words(&huge(4_294_967_295.0)).is_ok());
            assert_eq!(
                batch_from_words(&huge(4_294_967_296.0)),
                Err(BatchWordsError::Fields(vec![(
                    BatchField::Records,
                    NotRecords
                )]))
            );
        }

        /// `Rate` は 0 を受け入れない。0 で割ることはない。
        #[test]
        fn 境界値_処理速度が0と0_001_なら_rate_の範囲の外と_ok() {
            let at = |records_per_second| BatchWords {
                records_per_second,
                ..words()
            };
            assert_eq!(
                batch_from_words(&at(0.0)),
                Err(BatchWordsError::Fields(vec![(
                    BatchField::RecordsPerSecond,
                    Value(OutOfRange::Rate)
                )]))
            );
            assert!(batch_from_words(&at(0.001)).is_ok());
        }

        #[test]
        fn 同値分割_省略できる2項目を省く_なら_ok() {
            let omitted = BatchWords {
                checkpoint_interval: None,
                visibility_timeout: None,
                ..words()
            };
            assert!(batch_from_words(&omitted).is_ok());
        }
    }

    mod batch_が断った入力を項目の誤りか_spec_の誤りに写す {
        use slo_model::{OutOfRange, Violation};
        use slo_template::BatchProblem::{ExceedsShare, Zero};
        use slo_template::{BatchField, BatchWords, BatchWordsError, batch_from_words};

        use super::words;

        #[test]
        fn 境界値_worker_が0台と1台_なら_zero_と_ok() {
            let with = |workers| BatchWords {
                workers,
                checkpoint_interval: None,
                ..words()
            };
            assert_eq!(
                batch_from_words(&with(0.0)),
                Err(BatchWordsError::Fields(vec![(BatchField::Workers, Zero)]))
            );
            assert!(batch_from_words(&with(1.0)).is_ok());
        }

        /// 10 件を 2 台で分けると、1 台の担当分は 5 件である。
        #[test]
        fn 境界値_checkpoint_の間隔が担当分ちょうどの5件と6件_なら_ok_と_exceeds_share() {
            let every = |interval| BatchWords {
                checkpoint_interval: Some(interval),
                ..words()
            };
            assert!(batch_from_words(&every(5.0)).is_ok());
            assert_eq!(
                batch_from_words(&every(6.0)),
                Err(BatchWordsError::Fields(vec![(
                    BatchField::CheckpointInterval,
                    ExceedsShare
                )]))
            );
        }

        #[test]
        fn 同値分割_item_が100万個を超える_なら_spec_の中の場所つきの誤り() {
            let too_many = BatchWords {
                records: 3_000_003.0,
                checkpoint_interval: Some(1.0),
                ..words()
            };
            let Err(BatchWordsError::Spec(errors)) = batch_from_words(&too_many) else {
                panic!("Spec の誤りではない");
            };
            let errors: Vec<_> = errors
                .into_iter()
                .map(|error| (error.path.to_string(), error.violation))
                .collect();
            assert_eq!(
                errors,
                [(
                    "workload.items".to_owned(),
                    Violation::Value(OutOfRange::Count)
                )]
            );
        }
    }
}
