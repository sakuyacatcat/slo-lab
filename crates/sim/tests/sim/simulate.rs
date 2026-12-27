use proptest::prelude::*;
use slo_model::unvalidated as raw;
use slo_model::{Fault, Load};
use slo_sim::RunLimit;

use crate::setup::{CRASH, STORE, SYNC, at, backlog, latency, seconds_at, web};

/// `open_specs` の負荷は毎秒 4 件まで。
fn short() -> RunLimit {
    seconds_at(100, 4)
}

fn faults() -> impl Strategy<Value = Vec<raw::TimedFault>> {
    let fault = prop_oneof![Just(CRASH), Just(STORE)];
    prop::collection::vec((fault, 0.0..1.0_f64), 0..=3).prop_map(|faults| {
        let faults = faults.into_iter();
        faults.map(|(fault, share)| at(fault, share)).collect()
    })
}

fn stage(service: f64) -> impl Strategy<Value = raw::Stage> {
    let redelivery = (any::<bool>(), 0.5..4.0_f64).prop_map(move |(from_start, times)| {
        let timeout = times * service;
        if from_start {
            raw::Redelivery::Visibility { timeout }
        } else {
            raw::Redelivery::ClientRetry { timeout }
        }
    });
    let ack = prop_oneof![
        (0.0..=1.0_f64).prop_map(|effect_at| raw::AckOrder::AfterEffect { effect_at }),
        Just(raw::AckOrder::BeforeEffect),
    ];
    let time = prop_oneof![
        Just(raw::ServiceTime::Fixed(service)),
        Just(raw::ServiceTime::Exponential { mean: service }),
    ];
    let nodes = prop_oneof![
        Just(raw::StoreNodes::Single),
        Just(SYNC),
        (0.0..service).prop_map(move |lag| raw::StoreNodes::Standby {
            replication: raw::Replication::Async { lag },
            failover: 0.3 * service,
        }),
    ];
    (
        1..=3_u32,
        redelivery,
        ack,
        1..=3_u32,
        1..=2_u32,
        time,
        nodes,
        any::<bool>(),
    )
        .prop_map(
            |(
                max_attempts,
                redelivery,
                ack,
                replicas,
                concurrency,
                service,
                nodes,
                idempotent_effect,
            )| {
                raw::Stage {
                    delivery: raw::Delivery {
                        max_attempts: max_attempts.into(),
                        redelivery,
                        ack,
                    },
                    pool: raw::Pool {
                        replicas: replicas.into(),
                        concurrency: concurrency.into(),
                        service,
                    },
                    store: raw::Store {
                        nodes,
                        idempotent_effect,
                    },
                }
            },
        )
}

/// 障害の時刻の割合を、`start` から `length` 秒のあいだの時刻に直す。障害の上限は、起こす回数ちょうど。
fn with_scenarios(
    mut spec: raw::Spec,
    scenarios: Vec<(Load, Vec<raw::TimedFault>)>,
    (start, length): (f64, f64),
) -> raw::Spec {
    let most = |fault: Fault| {
        let counts = scenarios
            .iter()
            .map(|(_, faults)| faults.iter().filter(|timed| timed.fault == fault).count());
        u32::try_from(counts.max().unwrap_or(0)).unwrap().into()
    };
    spec.faults = raw::FaultBounds {
        processor_crashes: most(CRASH),
        store_failures: most(STORE),
    };
    spec.scenarios = scenarios
        .iter()
        .map(|(load, faults)| {
            let faults = faults.iter().map(|timed| match timed.at {
                raw::FaultTime::At(share) => at(timed.fault, start + share * length),
                raw::FaultTime::Sweep { .. } => *timed,
            });
            raw::Scenario {
                load: *load,
                faults: faults.collect(),
            }
        })
        .collect();
    spec
}

/// 1 件に約 1 秒かかり、毎秒数件が届く Web。場面は 3 つまで。
fn open_specs() -> impl Strategy<Value = raw::Spec> {
    let scenario = (prop_oneof![Just(Load::Normal), Just(Load::Peak)], faults());
    let scenarios = prop::collection::vec(scenario, 1..=3);
    (stage(1.0), 0.1..2.0_f64, 0.0..2.0_f64, scenarios).prop_map(
        |(stage, normal, more, scenarios)| {
            let mut spec = web();
            spec.stage = stage;
            spec.workload = raw::Workload::Open {
                normal,
                peak: normal + more,
            };
            spec.slos = vec![latency(2.0)];
            with_scenarios(spec, scenarios, (0.0, 70.0))
        },
    )
}

/// 1 件に約 100 秒かかる batch。場面は 1 つ。
fn backlog_specs() -> impl Strategy<Value = raw::Spec> {
    (stage(100.0), 1..=5_u32, faults()).prop_map(|(stage, items, faults)| {
        let mut spec = backlog(items);
        spec.stage = stage;
        spec.slos = vec![latency(150.0)];
        with_scenarios(spec, vec![(Load::Backlog, faults)], (950.0, 600.0))
    })
}

mod 同じ入力と_seed_から同じ結果を返す {
    use proptest::prelude::*;
    use slo_sim::simulate;

    use super::{backlog_specs, open_specs, short};
    use crate::setup::{config, validated};

    proptest! {
        #![proptest_config(config())]

        #[test]
        fn 性質_任意の構成とseed_なら_2回の結果が文字列でも一致する(
            spec in prop_oneof![open_specs(), backlog_specs()],
            seed in any::<u32>(),
        ) {
            let spec = validated(&spec);
            let [first, second] = [(), ()].map(|()| simulate(&spec, seed, short()));
            prop_assert_eq!(format!("{first:?}"), format!("{second:?}"));
        }
    }
}

mod 場面ごとの結果を並び順に返し場面どうしは影響しない {
    use proptest::prelude::*;
    use slo_model::Load;
    use slo_model::unvalidated::{Scenario, Spec};
    use slo_sim::{Simulated, simulate};

    use super::{open_specs, short};
    use crate::setup::{CRASH, at, config, seconds_at, validated, web};

    #[test]
    fn 同値分割_ピークの停止と通常_なら_ピークの件数と障害の結果が先に並ぶ() {
        let scenario = |load, faults| Scenario { load, faults };
        let spec = Spec {
            scenarios: vec![
                scenario(Load::Peak, vec![at(CRASH, 1.0)]),
                scenario(Load::Normal, Vec::new()),
            ],
            ..web()
        };
        let results = simulate(&validated(&spec), 1, seconds_at(20, 450));
        let [
            Simulated::Open {
                counts: peak,
                incident: Some(_),
                ..
            },
            Simulated::Open {
                counts: normal,
                incident: None,
                ..
            },
        ] = results.as_slice()
        else {
            panic!("{results:?}");
        };
        assert!(peak.arrivals > 2 * normal.arrivals);
    }

    proptest! {
        #![proptest_config(config())]

        #[test]
        fn 性質_任意の構成と3つまでの場面_なら_場面を1つずつ渡した結果と一致する(
            spec in open_specs(),
            seed in any::<u32>(),
        ) {
            let together = simulate(&validated(&spec), seed, short());
            let alone: Vec<_> = spec
                .scenarios
                .iter()
                .flat_map(|scenario| {
                    let scenarios = vec![scenario.clone()];
                    simulate(&validated(&Spec { scenarios, ..spec.clone() }), seed, short())
                })
                .collect();
            prop_assert_eq!(together, alone);
        }
    }
}

mod 到着した件数は成功とあきらめと未決の和に等しい {
    use proptest::prelude::*;
    use slo_model::Workload;
    use slo_sim::{Simulated, simulate};

    use super::{backlog_specs, open_specs, short};
    use crate::setup::{config, validated};

    proptest! {
        #![proptest_config(config())]

        #[test]
        fn 性質_任意の構成とseed_なら_件数が保存され内訳は全体を超えない(
            spec in prop_oneof![open_specs(), backlog_specs()],
            seed in any::<u32>(),
        ) {
            let spec = validated(&spec);
            let max_attempts = spec.stage().delivery().max_attempts().get();
            for result in simulate(&spec, seed, short()) {
                let (Simulated::Open { counts, .. } | Simulated::Backlog { counts, .. }) = result;
                prop_assert_eq!(
                    counts.arrivals,
                    counts.succeeded + counts.gave_up + counts.pending
                );
                if let Workload::Backlog { items, .. } = spec.workload() {
                    prop_assert_eq!(counts.arrivals, items.get());
                }
                prop_assert!(counts.lost <= counts.succeeded);
                prop_assert!(counts.within[0].succeeded <= counts.succeeded);
                prop_assert!(counts.duplicates <= counts.arrivals * (max_attempts - 1));
                prop_assert!(counts.live_timeouts <= counts.arrivals * max_attempts);
            }
        }
    }
}

mod 安全性について_checker_と同じ向きを指す {
    use proptest::prelude::*;
    use slo_kernel::{no_duplicate_effect, no_lost_acked_work};
    use slo_model::unvalidated::{
        AckOrder, FaultBounds, Replication, Spec, StoreNodes, TimedFault,
    };
    use slo_sim::{Counts, Simulated, simulate};

    use super::{backlog_specs, open_specs, short};
    use crate::reachable::reaches;
    use crate::setup::{CRASH, STORE, backlog, config, run_backlog, sweep, validated};

    /// 重複と欠損を観測したか。
    fn observed(counts: &Counts) -> [bool; 2] {
        [counts.duplicates > 0, counts.lost > 0]
    }

    /// 重複と欠損が、Item 1 個で到達できる状態のどれかにあるか。
    fn possible(spec: &Spec) -> [bool; 2] {
        let spec = validated(spec);
        [
            reaches(&spec, |state| !no_duplicate_effect(state)),
            reaches(&spec, |state| !no_lost_acked_work(state)),
        ]
    }

    /// 設計の判定表の 9 構成。4 件を 2 台で処理し、障害の時刻をそれぞれ 8 通り試す。
    /// 障害が 3 つの構成は、4 通りずつ試す。1 つの場面で試せる組は 64 までである (ADR-0038)。
    #[test]
    fn デシジョンテーブル_判定表の9構成_なら_違反と判定した性質だけ障害の実行で破れる() {
        let crash = sweep(CRASH, 8);
        let store = sweep(STORE, 8);
        type Change = fn(&mut Spec);
        let table: [(&str, Change, &[TimedFault], [bool; 2]); 9] = [
            (
                "retry なし",
                |spec| spec.stage.delivery.max_attempts = 1.0,
                &[crash],
                [false, false],
            ),
            ("retry あり、冪等なし", |_| {}, &[crash], [true, false]),
            (
                "retry あり、冪等あり",
                |spec| spec.stage.store.idempotent_effect = true,
                &[crash],
                [false, false],
            ),
            (
                "replica 1 台",
                |spec| {
                    spec.stage.store.idempotent_effect = true;
                    spec.stage.pool.replicas = 1.0;
                },
                &[crash],
                [false, false],
            ),
            (
                "Store 1 台、Store 障害 1 回",
                |spec| {
                    spec.stage.store.idempotent_effect = true;
                    spec.stage.store.nodes = StoreNodes::Single;
                },
                &[crash, store],
                [false, true],
            ),
            (
                "Store 非同期複製、Store 障害 1 回",
                |spec| {
                    spec.stage.store.idempotent_effect = true;
                    spec.stage.store.nodes = StoreNodes::Standby {
                        replication: Replication::Async { lag: 70.0 },
                        failover: 30.0,
                    };
                },
                &[crash, store],
                [false, true],
            ),
            (
                "Store 同期複製、Store 障害 1 回",
                |spec| spec.stage.store.idempotent_effect = true,
                &[crash, store],
                [false, false],
            ),
            (
                "Store 同期複製、Store 障害 2 回",
                |spec| spec.stage.store.idempotent_effect = true,
                &[sweep(CRASH, 4), sweep(STORE, 4), sweep(STORE, 4)],
                [false, true],
            ),
            (
                "effect の前に ack",
                |spec| {
                    spec.stage.store.idempotent_effect = true;
                    spec.stage.delivery.ack = AckOrder::BeforeEffect;
                },
                &[crash],
                [false, true],
            ),
        ];
        for (label, change, faults, expected) in table {
            let mut spec = backlog(4);
            spec.stage.delivery.max_attempts = 2.0;
            change(&mut spec);
            spec.faults = FaultBounds {
                processor_crashes: 1.0,
                store_failures: u32::try_from(faults.len() - 1).unwrap().into(),
            };
            let (counts, _) = run_backlog(&spec, faults);
            assert_eq!(observed(&counts), expected, "{label}: {counts:?}");
            assert_eq!(possible(&spec), expected, "{label}");
        }
    }

    proptest! {
        #![proptest_config(config())]

        #[test]
        fn 性質_任意の構成と障害の時刻とseed_なら_観測した違反は到達できる状態にもある(
            spec in prop_oneof![open_specs(), backlog_specs()],
            seed in any::<u32>(),
        ) {
            let observations = simulate(&validated(&spec), seed, short());
            let mut seen = [false, false];
            for result in &observations {
                let (Simulated::Open { counts, .. } | Simulated::Backlog { counts, .. }) = result;
                for (seen, now) in seen.iter_mut().zip(observed(counts)) {
                    *seen |= now;
                }
            }
            if seen != [false, false] {
                let possible = possible(&spec);
                prop_assert!(!seen[0] || possible[0], "重複: {observations:?}");
                prop_assert!(!seen[1] || possible[1], "欠損: {observations:?}");
            }
        }
    }
}
