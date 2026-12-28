mod 判定表の構成に期待どおりの判定と最短の反例を返す {
    use slo_check::{CheckOutcome, StateLimit};

    use crate::setup::{Ack, BASE, Nodes, Setup, WEB};
    use crate::verdict::Verdict::{Holds, Violated};
    use crate::verdict::{AMPLE, ONE, Verdict, outcomes, verdicts};

    /// 判定と反例の手数の期待値は、使い捨てプロトタイプの `model_shape.py quick` の出力。
    /// プロトタイプは計画の P14 で消した。git の履歴 (commit `14a7900` まで) にある。
    ///
    /// 状態の数は、処理役の番号の付け替えで移り合う状態を 1 つと数えた数である (ADR-0045)。
    /// プロトタイプは、移り合う状態を別々に数えていた。処理役 2 台の「retry あり、冪等あり」は 123 と 33 だった。
    /// まとめた数は、素朴な全探索が訪れた状態を、代表ごとに数えた数と一致する (下の突き合わせ)。
    fn check(table: &[(&str, Setup, [Verdict; 3])]) {
        let actual: Vec<_> = table
            .iter()
            .map(|&(label, setup, _)| (label, verdicts(setup, ONE, AMPLE)))
            .collect();
        let expected: Vec<_> = table.iter().map(|row| (row.0, row.2)).collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn デシジョンテーブル_判定表の9構成_なら_判定と反例の手数はプロトタイプと一致し状態の数は番号の付け替えをまとめた数()
     {
        check(&[
            (
                "retry なし",
                Setup {
                    max_attempts: 1,
                    idempotent: false,
                    ..BASE
                },
                [Holds(21), Holds(21), Violated(3)],
            ),
            (
                "retry あり、冪等なし",
                Setup {
                    idempotent: false,
                    ..BASE
                },
                [Violated(6), Holds(73), Holds(20)],
            ),
            (
                "retry あり、冪等あり",
                BASE,
                [Holds(68), Holds(68), Holds(18)],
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
                [Holds(129), Violated(5), Violated(1)],
            ),
            (
                "Store 非同期複製、Store 障害 1 回",
                Setup {
                    nodes: Nodes::Async,
                    store_failures: 1,
                    ..BASE
                },
                [Holds(313), Violated(5), Violated(4)],
            ),
            (
                "Store 同期複製、Store 障害 1 回",
                Setup {
                    store_failures: 1,
                    ..BASE
                },
                [Holds(204), Holds(204), Holds(54)],
            ),
            (
                "Store 同期複製、Store 障害 2 回",
                Setup {
                    store_failures: 2,
                    ..BASE
                },
                [Holds(265), Violated(7), Violated(3)],
            ),
            (
                "effect の前に ack",
                Setup {
                    ack: Ack::BeforeEffect,
                    ..BASE
                },
                [Holds(69), Violated(4), Violated(4)],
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

    /// 処理役が多いほど、番号の付け替えで移り合う状態が増える。まとめても答えが変わらないことを、3 台と 4 台で確かめる。
    /// 素朴な全探索は、4 台で停止 2 回、3 回まで届ける構成で、いちばん多くの状態を訪れる。
    #[test]
    fn デシジョンテーブル_処理役が3台と4台で届ける回数が3回までの構成_なら_すべて一致する() {
        for replicas in [3, 4] {
            for max_attempts in 1..=3 {
                for crashes in 0..=2 {
                    for (nodes, ack, store_failures, idempotent) in [
                        (Nodes::Sync, Ack::AfterEffect, 0, true),
                        (Nodes::Sync, Ack::AfterEffect, 0, false),
                        (Nodes::Async, Ack::AfterEffect, 1, true),
                        (Nodes::Single, Ack::BeforeEffect, 1, false),
                    ] {
                        compare(
                            Setup {
                                max_attempts,
                                replicas,
                                crashes,
                                store_failures,
                                nodes,
                                idempotent,
                                ack,
                            },
                            ONE,
                        );
                    }
                }
            }
        }
    }

    /// Item が 2 個あると、2 台がそれぞれ別の Item を持つ状態が現れる。
    #[test]
    fn デシジョンテーブル_処理役が3台でitem2個の構成_なら_すべて一致する() {
        for crashes in 0..=2 {
            for (ack, idempotent) in [(Ack::AfterEffect, true), (Ack::BeforeEffect, false)] {
                compare(
                    Setup {
                        max_attempts: 1,
                        replicas: 3,
                        crashes,
                        store_failures: 1,
                        nodes: Nodes::Async,
                        idempotent,
                        ack,
                    },
                    TWO,
                );
            }
        }
    }
}

mod 処理役の台数を増やしても調べる状態の数は増えない {
    use slo_check::CheckOutcome;

    use crate::setup::{Ack, Nodes, Setup, WEB};
    use crate::verdict::{AMPLE, ONE, outcomes};

    /// 届ける回数の上限と停止の回数の上限を足した数より多い台数は、どれも同じ答えになる。
    /// 何も持たない処理役が、いつも 1 台は残るからである。反例の手順も、状態の数も変わらない。
    #[test]
    fn デシジョンテーブル_4台と5台と1000台と100万台_なら_判定も反例の手順も状態の数も同じ() {
        for setup in [
            WEB,
            Setup {
                idempotent: false,
                ..WEB
            },
            Setup {
                ack: Ack::BeforeEffect,
                ..WEB
            },
            Setup {
                nodes: Nodes::Async,
                store_failures: 1,
                ..WEB
            },
        ] {
            let at = |replicas| outcomes(Setup { replicas, ..setup }, ONE, AMPLE);
            let four = at(4);
            for replicas in [5, 1_000, 1_000_000] {
                assert_eq!(at(replicas), four, "{replicas} {setup:?}");
            }
        }
    }

    /// 既定の Web の構成は、2 回まで届け、停止は 1 回まで。3 台あれば、何も持たない処理役が 1 台残る。
    #[test]
    fn 境界値_既定の構成で処理役が2台と3台と4台_なら_状態の数は68と74と74() {
        let states =
            |replicas| match outcomes(Setup { replicas, ..WEB }, ONE, AMPLE).no_duplicate_effect {
                CheckOutcome::Holds { states, .. } => Some(states),
                _ => None,
            };
        assert_eq!([2, 3, 4].map(states), [Some(68), Some(74), Some(74)]);
    }
}

mod 状態の数の上限で止まったら成り立つと言わない {
    use proptest::prelude::*;
    use slo_check::StateLimit;
    use slo_kernel::Timing;

    use crate::naive::{count, layers};
    use crate::setup::{BASE, Setup, WEB, config, setups};
    use crate::verdict::Verdict::{Holds, LimitReached, Violated};
    use crate::verdict::{AMPLE, ONE, verdicts};

    /// 既定の構成の状態の数は、`Spurious` が 74、`Timely` が 18。番号の付け替えをまとめる前は、276 と 63 だった (ADR-0024)。
    #[test]
    fn 境界値_既定の構成の状態の数とその1つ下の上限_なら_足りないときだけ_limit_reached() {
        for (limit, expected) in [
            (74, [Holds(74), Holds(74), Holds(18)]),
            (73, [LimitReached(73), LimitReached(73), Holds(18)]),
            (18, [LimitReached(18), LimitReached(18), Holds(18)]),
            (17, [LimitReached(17); 3]),
            (0, [LimitReached(0); 3]),
        ] {
            assert_eq!(verdicts(WEB, ONE, StateLimit(limit)), expected, "{limit}");
        }
    }

    /// 全状態の数は、冪等なしが 73 と 20、処理役 1 台が 42 と 12。1 台の構成は、まとめても数が変わらない。
    #[test]
    fn 境界値_全状態の数より1つ小さい上限_なら_違反を返しほかの性質は_limit_reached() {
        let duplicating = Setup {
            idempotent: false,
            ..BASE
        };
        assert_eq!(
            verdicts(duplicating, ONE, StateLimit(72)),
            [Violated(6), LimitReached(72), Holds(20)]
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
                    let near = count(&layers[..=length]);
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
    mod ブラウザの中で調べる状態の数の上限を返す {
        use slo_check::StateLimit;

        /// 上限は、台数によらない。処理役の番号の付け替えをまとめるので、状態 1 つを調べる仕事は、台数で増えない (ADR-0045)。
        #[test]
        fn 同値分割_引数なし_なら_10万() {
            assert_eq!(StateLimit::browser(), StateLimit(100_000));
        }
    }
}
