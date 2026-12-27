mod 判定表の構成に期待どおりの判定と最短の反例を返す {
    use slo_check::{CheckOutcome, StateLimit};

    use crate::setup::{Ack, BASE, Nodes, Setup, WEB};
    use crate::verdict::Verdict::{Holds, Violated};
    use crate::verdict::{AMPLE, ONE, Verdict, outcomes, verdicts};

    /// 期待値は、使い捨てプロトタイプの `model_shape.py quick` の出力。
    /// プロトタイプは計画の P14 で消した。git の履歴 (commit `14a7900` まで) にある。
    fn check(table: &[(&str, Setup, [Verdict; 3])]) {
        let actual: Vec<_> = table
            .iter()
            .map(|&(label, setup, _)| (label, verdicts(setup, ONE, AMPLE)))
            .collect();
        let expected: Vec<_> = table.iter().map(|row| (row.0, row.2)).collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn デシジョンテーブル_判定表の9構成_なら_判定と反例の手数と状態の数がプロトタイプと一致する() {
        check(&[
            (
                "retry なし",
                Setup {
                    max_attempts: 1,
                    idempotent: false,
                    ..BASE
                },
                [Holds(37), Holds(37), Violated(3)],
            ),
            (
                "retry あり、冪等なし",
                Setup {
                    idempotent: false,
                    ..BASE
                },
                [Violated(6), Holds(133), Holds(37)],
            ),
            (
                "retry あり、冪等あり",
                BASE,
                [Holds(123), Holds(123), Holds(33)],
            ),
            (
                "replica 1 台",
                Setup {
                    replicas: 1,
                    ..BASE
                },
                [Holds(42), Holds(42), Violated(1)],
            ),
            (
                "Store 1 台、Store 障害 1 回",
                Setup {
                    nodes: Nodes::Single,
                    store_failures: 1,
                    ..BASE
                },
                [Holds(232), Violated(5), Violated(1)],
            ),
            (
                "Store 非同期複製、Store 障害 1 回",
                Setup {
                    nodes: Nodes::Async,
                    store_failures: 1,
                    ..BASE
                },
                [Holds(566), Violated(5), Violated(4)],
            ),
            (
                "Store 同期複製、Store 障害 1 回",
                Setup {
                    store_failures: 1,
                    ..BASE
                },
                [Holds(369), Holds(369), Holds(99)],
            ),
            (
                "Store 同期複製、Store 障害 2 回",
                Setup {
                    store_failures: 2,
                    ..BASE
                },
                [Holds(478), Violated(7), Violated(3)],
            ),
            (
                "effect の前に ack",
                Setup {
                    ack: Ack::BeforeEffect,
                    ..BASE
                },
                [Holds(125), Violated(4), Violated(4)],
            ),
        ]);
    }

    /// 期待値は、プロトタイプの `check` に同じ構成を渡した出力。
    #[test]
    fn デシジョンテーブル_安全性を2つとも破る構成_なら_3つの性質の反例をすべて返す() {
        check(&[
            (
                "冪等なし、Store 非同期複製、Store 障害 1 回",
                Setup {
                    idempotent: false,
                    nodes: Nodes::Async,
                    store_failures: 1,
                    ..BASE
                },
                [Violated(6), Violated(5), Violated(4)],
            ),
            (
                "冪等なし、effect の前に ack",
                Setup {
                    idempotent: false,
                    ack: Ack::BeforeEffect,
                    ..BASE
                },
                [Violated(8), Violated(4), Violated(4)],
            ),
        ]);
    }

    #[test]
    fn 同値分割_3通りの結果_なら_どれも渡した障害の上限を持つ() {
        let setup = Setup {
            store_failures: 2,
            ..WEB
        };
        let (_, faults) = setup.validated();
        for limit in [AMPLE, StateLimit(1)] {
            let outcomes = outcomes(setup, ONE, limit);
            for outcome in [outcomes.no_duplicate_effect, outcomes.always_completable] {
                let (CheckOutcome::Holds { bounds, .. }
                | CheckOutcome::Violated { bounds, .. }
                | CheckOutcome::LimitReached { bounds, .. }) = outcome;
                assert_eq!(bounds, faults);
            }
        }
    }
}

mod 反例は初期状態から実際に起きる手順である {
    use proptest::prelude::*;
    use slo_check::{CheckOutcome, StateLimit};
    use slo_kernel::{
        Action, State, Timing, apply, guard, no_duplicate_effect, no_lost_acked_work,
    };
    use slo_model::Stage;

    use crate::naive::completable;
    use crate::setup::{Setup, config, setups};
    use crate::verdict::{ONE, TWO, outcomes};

    /// 初期状態から順に、手を 1 つずつ適用した状態の列。
    fn replay(setup: Setup, timing: Timing, trace: &[Action]) -> (Stage, Vec<State>) {
        let (stage, initial) = setup.initial();
        let mut states = vec![initial.clone()];
        let mut state = initial;
        for &action in trace {
            assert!(
                guard(&stage, &state, action, timing),
                "{action:?} が通らない: {trace:?}"
            );
            apply(&stage, &mut state, action);
            states.push(state.clone());
        }
        (stage, states)
    }

    fn assert_broken_only_at_the_end(
        setup: Setup,
        timing: Timing,
        outcome: &CheckOutcome,
        holds: impl Fn(&Stage, &State) -> bool,
    ) {
        if let CheckOutcome::Violated { trace, .. } = outcome {
            let (stage, states) = replay(setup, timing, trace);
            let broken = states.iter().position(|state| !holds(&stage, state));
            assert_eq!(broken, Some(trace.len()), "{trace:?}");
        }
    }

    proptest! {
        #![proptest_config(config())]

        #[test]
        fn 性質_任意の構成とitemの数と状態の数の上限_なら_反例は全手が_guard_を通り最後の手で初めて性質を破る(
            setup in setups(),
            items in prop_oneof![Just(ONE), Just(TWO)],
            limit in 0..=1_000_u32,
        ) {
            let outcomes = outcomes(setup, items, StateLimit(limit));
            assert_broken_only_at_the_end(setup, Timing::Spurious, &outcomes.no_duplicate_effect, |_, state| {
                no_duplicate_effect(state)
            });
            assert_broken_only_at_the_end(setup, Timing::Spurious, &outcomes.no_lost_acked_work, |_, state| {
                no_lost_acked_work(state)
            });
            assert_broken_only_at_the_end(setup, Timing::Timely, &outcomes.always_completable, |stage, state| {
                completable(stage, state, items)
            });
        }
    }
}

mod 障害の上限を増やしても違反は消えない {
    use proptest::prelude::*;

    use crate::setup::{Setup, config, setups};
    use crate::verdict::{AMPLE, ONE, Verdict, verdicts};

    proptest! {
        #![proptest_config(config())]

        #[test]
        fn 性質_任意の構成と増やす回数_なら_違反は残り反例は長くならない(
            setup in setups(),
            crashes in 0..=1_u32,
            store_failures in 0..=1_u32,
        ) {
            let more = Setup {
                crashes: setup.crashes + crashes,
                store_failures: setup.store_failures + store_failures,
                ..setup
            };
            for (few, many) in verdicts(setup, ONE, AMPLE).into_iter().zip(verdicts(more, ONE, AMPLE)) {
                if let Verdict::Violated(length) = few {
                    prop_assert!(matches!(many, Verdict::Violated(shorter) if shorter <= length), "{few:?} -> {many:?}");
                }
            }
        }
    }
}

mod 素朴な全探索と判定と反例の手数と状態の数が一致する {
    use slo_kernel::ItemId;

    use crate::naive;
    use crate::setup::{Ack, Nodes, Setup, grid};
    use crate::verdict::{AMPLE, ONE, TWO, verdicts};

    fn whole_grid() -> Vec<Setup> {
        [Nodes::Single, Nodes::Sync, Nodes::Async]
            .into_iter()
            .flat_map(|nodes| [Ack::AfterEffect, Ack::BeforeEffect].map(|ack| grid(nodes, ack)))
            .flatten()
            .collect()
    }

    fn compare(setup: Setup, items: &[ItemId]) {
        assert_eq!(
            verdicts(setup, items, AMPLE),
            naive::verdicts(setup, items),
            "{setup:?}"
        );
    }

    #[test]
    fn デシジョンテーブル_item1個の432構成_なら_すべて一致する() {
        for setup in whole_grid() {
            compare(setup, ONE);
        }
    }

    #[test]
    fn デシジョンテーブル_item2個でretryなしの216構成_なら_すべて一致する() {
        for setup in whole_grid() {
            if setup.max_attempts == 1 {
                compare(setup, TWO);
            }
        }
    }
}

mod 状態の数の上限で止まったら成り立つと言わない {
    use std::collections::BTreeSet;

    use proptest::prelude::*;
    use slo_check::StateLimit;
    use slo_kernel::Timing;

    use crate::naive::layers;
    use crate::setup::{BASE, Setup, WEB, config, setups};
    use crate::verdict::Verdict::{Holds, LimitReached, Violated};
    use crate::verdict::{AMPLE, ONE, verdicts};

    /// 既定の構成の状態の数は、`Spurious` が 276、`Timely` が 63 (ADR-0024)。
    #[test]
    fn 境界値_既定の構成の状態の数とその1つ下の上限_なら_足りないときだけ_limit_reached() {
        for (limit, expected) in [
            (276, [Holds(276), Holds(276), Holds(63)]),
            (275, [LimitReached(275), LimitReached(275), Holds(63)]),
            (63, [LimitReached(63), LimitReached(63), Holds(63)]),
            (62, [LimitReached(62); 3]),
            (0, [LimitReached(0); 3]),
        ] {
            assert_eq!(verdicts(WEB, ONE, StateLimit(limit)), expected, "{limit}");
        }
    }

    /// 全状態の数は、冪等なしが 133 と 37、処理役 1 台が 42 と 12 (プロトタイプの出力)。
    #[test]
    fn 境界値_全状態の数より1つ小さい上限_なら_違反を返しほかの性質は_limit_reached() {
        let duplicating = Setup {
            idempotent: false,
            ..BASE
        };
        assert_eq!(
            verdicts(duplicating, ONE, StateLimit(132)),
            [Violated(6), LimitReached(132), Holds(37)]
        );
        let lone = Setup {
            replicas: 1,
            ..BASE
        };
        assert_eq!(
            verdicts(lone, ONE, StateLimit(11)),
            [LimitReached(11), LimitReached(11), Violated(1)]
        );
    }

    proptest! {
        #![proptest_config(config())]

        #[test]
        fn 性質_任意の構成と上限_なら_上限なしと同じ結果か_limit_reached_になる(
            setup in setups(),
            limit in 0..=600_u32,
        ) {
            let full = verdicts(setup, ONE, AMPLE);
            for (cut, full) in verdicts(setup, ONE, StateLimit(limit)).into_iter().zip(full) {
                prop_assert!(cut == full || cut == LimitReached(limit), "{cut:?}, {full:?}");
                if let Holds(states) = full {
                    prop_assert_eq!(cut == full, states <= limit);
                }
            }
        }

        #[test]
        fn 性質_任意の構成と違反までの手数で着く状態がちょうど入る上限_なら_安全性の違反を返す(setup in setups()) {
            let (stage, initial) = setup.initial();
            let layers = layers(&stage, &initial, ONE, Timing::Spurious, |_| true);
            let full = verdicts(setup, ONE, AMPLE);
            for property in [0, 1] {
                if let Violated(length) = full[property] {
                    let near: usize = layers[..=length].iter().map(BTreeSet::len).sum();
                    let limit = StateLimit(near.try_into().expect("u32 に収まる"));
                    prop_assert_eq!(verdicts(setup, ONE, limit)[property], Violated(length));
                }
            }
        }
    }
}

mod item_が1個でも2個でも判定が変わらない {
    use std::mem::discriminant;

    use crate::setup::{Ack, Nodes, grid};
    use crate::verdict::{AMPLE, ONE, TWO, verdicts};

    fn compare(nodes: Nodes, ack: Ack) {
        for setup in grid(nodes, ack) {
            let [one, two] = [ONE, TWO]
                .map(|items| verdicts(setup, items, AMPLE).map(|verdict| discriminant(&verdict)));
            assert_eq!(one, two, "{setup:?}");
        }
    }

    #[test]
    fn デシジョンテーブル_store1台でeffectが先の72構成_なら_すべて同じ判定() {
        compare(Nodes::Single, Ack::AfterEffect);
    }

    #[test]
    fn デシジョンテーブル_store1台でackが先の72構成_なら_すべて同じ判定() {
        compare(Nodes::Single, Ack::BeforeEffect);
    }

    #[test]
    fn デシジョンテーブル_同期複製でeffectが先の72構成_なら_すべて同じ判定() {
        compare(Nodes::Sync, Ack::AfterEffect);
    }

    #[test]
    fn デシジョンテーブル_同期複製でackが先の72構成_なら_すべて同じ判定() {
        compare(Nodes::Sync, Ack::BeforeEffect);
    }

    #[test]
    fn デシジョンテーブル_非同期複製でeffectが先の72構成_なら_すべて同じ判定() {
        compare(Nodes::Async, Ack::AfterEffect);
    }

    #[test]
    fn デシジョンテーブル_非同期複製でackが先の72構成_なら_すべて同じ判定() {
        compare(Nodes::Async, Ack::BeforeEffect);
    }
}

mod state_limit_browser {
    mod 状態の数と処理役の数の積が200万を超えない上限を返す {
        use slo_check::StateLimit;
        use slo_model::Count;

        fn browser(replicas: u32) -> StateLimit {
            StateLimit::browser(Count::try_new(replicas).expect("受理範囲の中"))
        }

        /// 20 台までは、状態の数だけで決める (ADR-0038)。
        #[test]
        fn 境界値_処理役が0台と1台と20台と21台_なら_10万と10万と10万と95238() {
            for (replicas, states) in [(0, 100_000), (1, 100_000), (20, 100_000), (21, 95_238)] {
                assert_eq!(browser(replicas), StateLimit(states), "{replicas}");
            }
        }

        #[test]
        fn 境界値_処理役が1000台と受理範囲の上限の100万台_なら_2000と2() {
            assert_eq!(browser(1_000), StateLimit(2_000));
            assert_eq!(browser(1_000_000), StateLimit(2));
        }

        #[test]
        fn 同値分割_21台以上のどの台数_なら_積は200万以下() {
            for replicas in [21, 99, 1_000, 33_333, 1_000_000] {
                let StateLimit(states) = browser(replicas);
                assert!(
                    u64::from(states) * u64::from(replicas) <= 2_000_000,
                    "{replicas}"
                );
            }
        }
    }
}
