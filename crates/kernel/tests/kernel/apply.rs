use slo_kernel::{Attempt, AttemptId, ItemId, Phase};

use crate::run::{ITEM, Run};

fn phase(run: &Run, attempt: u32) -> Option<Phase> {
    run.state
        .attempt(AttemptId(attempt))
        .map(|attempt| attempt.phase)
}

fn waiting(item: ItemId) -> Option<Attempt> {
    let phase = Phase::Waiting;
    Some(Attempt { item, phase })
}

mod dispatch_は回数を1つ使い待っている_attempt_を足す {
    use slo_kernel::{Action, AttemptId, ItemId};

    use super::{ITEM, waiting};
    use crate::run::{DISPATCH, Run, WEB, ack, crash, effect, start};

    #[test]
    fn 状態遷移_初期状態_なら_回数が1になり0番のattemptが待つ() {
        let initial = Run::new(WEB).state;
        assert_eq!(
            (initial.attempts(ITEM), initial.attempt(AttemptId(0))),
            (0, None)
        );

        let state = Run::after(WEB, &[DISPATCH]).state;
        assert_eq!((state.attempts(ITEM), state.outcome(ITEM)), (1, None));
        assert_eq!(state.attempt(AttemptId(0)), waiting(ITEM));
        assert_eq!(state.attempt(AttemptId(1)), None);
    }

    #[test]
    fn 状態遷移_attemptが生きている_なら_回数が2になり1番のattemptも待つ() {
        let state = Run::after(WEB, &[DISPATCH, DISPATCH]).state;
        assert_eq!(state.attempts(ITEM), 2);
        assert_eq!(state.attempt(AttemptId(0)), waiting(ITEM));
        assert_eq!(state.attempt(AttemptId(1)), waiting(ITEM));
    }

    #[test]
    fn 状態遷移_attemptが消えた_なら_消えた番号を使い回さない() {
        let state = Run::after(WEB, &[DISPATCH, start(0, 0), crash(0), DISPATCH]).state;
        assert_eq!(state.attempt(AttemptId(0)), None);
        assert_eq!(state.attempt(AttemptId(1)), waiting(ITEM));
    }

    #[test]
    fn 状態遷移_別のitem_なら_回数と結末と効果を分けて数える() {
        let other = ItemId(1);
        let steps = [
            DISPATCH,
            start(0, 0),
            effect(0),
            ack(0),
            Action::Dispatch(other),
        ];
        let state = Run::after(WEB, &steps).state;
        assert_eq!(
            (
                state.attempts(other),
                state.outcome(other),
                state.effects(other)
            ),
            (1, None, 0)
        );
        assert_eq!(state.attempt(AttemptId(1)), waiting(other));
    }
}

mod give_up_は結末をあきらめにする {
    use slo_kernel::{AttemptId, Outcome};

    use super::{ITEM, waiting};
    use crate::run::{DISPATCH, GIVE_UP, Run, WEB, ack, effect, start};

    #[test]
    fn 状態遷移_attemptが生きている_なら_あきらめになりattemptは残る() {
        let state = Run::after(WEB, &[DISPATCH, DISPATCH, GIVE_UP]).state;
        assert_eq!(state.outcome(ITEM), Some(Outcome::GaveUp));
        assert_eq!(state.attempt(AttemptId(0)), waiting(ITEM));
        assert_eq!(state.attempt(AttemptId(1)), waiting(ITEM));
    }

    #[test]
    fn 状態遷移_あきらめたあとにackが届く_なら_あきらめのまま() {
        let steps = [DISPATCH, DISPATCH, start(0, 0), GIVE_UP, effect(0), ack(0)];
        let state = Run::after(WEB, &steps).state;
        assert_eq!(
            (state.outcome(ITEM), state.effects(ITEM)),
            (Some(Outcome::GaveUp), 1)
        );
    }
}

mod start_は_attempt_を処理役に渡す {
    use slo_kernel::{Phase, ProcId};

    use super::phase;
    use crate::run::{DISPATCH, Run, WEB, start};

    #[test]
    fn 状態遷移_2つのattemptが待っている_なら_指した方だけが指した処理役で処理中になる() {
        let run = Run::after(WEB, &[DISPATCH, DISPATCH, start(1, 2)]);
        assert_eq!(phase(&run, 0), Some(Phase::Waiting));
        assert_eq!(phase(&run, 1), Some(Phase::Started(ProcId(2))));
    }
}

mod effect_は効果を残しあとが_ack_だけなら待つ {
    use slo_kernel::Action::{StoreFail, StoreRecover};
    use slo_kernel::{Phase, ProcId};

    use super::{ITEM, phase};
    use crate::run::{Ack, DISPATCH, Nodes, Run, Setup, WEB, ack, effect, start};

    #[test]
    fn 状態遷移_effectが先で処理中_なら_効果が1になりackを待つ() {
        let run = Run::after(WEB, &[DISPATCH, start(0, 1), effect(0)]);
        assert_eq!(
            (run.state.effects(ITEM), run.state.outcome(ITEM)),
            (1, None)
        );
        assert_eq!(phase(&run, 0), Some(Phase::Effected(ProcId(1))));
    }

    #[test]
    fn 状態遷移_ackが先でackを返した_なら_効果が1になりattemptは消える() {
        let ack_first = Setup {
            ack: Ack::BeforeEffect,
            ..WEB
        };
        let run = Run::after(ack_first, &[DISPATCH, start(0, 1), ack(0), effect(0)]);
        assert_eq!((run.state.effects(ITEM), phase(&run, 0)), (1, None));
    }

    #[test]
    fn デシジョンテーブル_2回目の効果と冪等とstoreの種類の組_なら_冪等なら1で冪等でなければ2になる()
    {
        for nodes in [Nodes::Single, Nodes::Sync, Nodes::Async] {
            for (idempotent, effects) in [(true, 1), (false, 2)] {
                let setup = Setup {
                    nodes,
                    idempotent,
                    ..WEB
                };
                let steps = [
                    DISPATCH,
                    DISPATCH,
                    start(0, 0),
                    start(1, 1),
                    effect(0),
                    effect(1),
                ];
                assert_eq!(
                    Run::after(setup, &steps).state.effects(ITEM),
                    effects,
                    "{setup:?}"
                );
            }
        }
    }

    #[test]
    fn 状態遷移_冪等なstoreが効果を失って引き継いだ_なら_効果をもう1回残す() {
        let setup = Setup {
            store_failures: 1,
            nodes: Nodes::Async,
            ..WEB
        };
        let steps = [
            DISPATCH,
            DISPATCH,
            start(0, 0),
            start(1, 1),
            effect(0),
            StoreFail,
            StoreRecover,
            effect(1),
        ];
        assert_eq!(Run::after(setup, &steps).state.effects(ITEM), 1);
    }
}

mod ack_は未決の結末を成功にしあとが_effect_だけなら待つ {
    use slo_kernel::{Outcome, Phase, ProcId};

    use super::{ITEM, phase};
    use crate::run::{Ack, DISPATCH, Run, Setup, WEB, ack, effect, start};

    #[test]
    fn 状態遷移_effectが先でeffectを残した_なら_成功しattemptは消える() {
        let run = Run::after(WEB, &[DISPATCH, start(0, 0), effect(0), ack(0)]);
        assert_eq!(
            (run.state.outcome(ITEM), phase(&run, 0)),
            (Some(Outcome::Succeeded), None)
        );
    }

    #[test]
    fn 状態遷移_ackが先で処理中_なら_成功しeffectを待つ() {
        let ack_first = Setup {
            ack: Ack::BeforeEffect,
            ..WEB
        };
        let run = Run::after(ack_first, &[DISPATCH, start(0, 1), ack(0)]);
        assert_eq!(
            (run.state.outcome(ITEM), run.state.effects(ITEM)),
            (Some(Outcome::Succeeded), 0)
        );
        assert_eq!(phase(&run, 0), Some(Phase::Acked(ProcId(1))));
    }
}

mod crash_は止まった処理役の_attempt_だけを消す {
    use slo_kernel::{Outcome, Phase, ProcId};

    use super::{ITEM, phase};
    use crate::run::{Ack, DISPATCH, Run, Setup, WEB, ack, crash, effect, start};

    const FOUR: Setup = Setup {
        max_attempts: 4,
        ..WEB
    };

    #[test]
    fn 状態遷移_処理中と待っているattempt_なら_止まった処理役のattemptをすべて消し残りは変えない() {
        let steps = [
            DISPATCH,
            DISPATCH,
            DISPATCH,
            DISPATCH,
            start(0, 0),
            start(1, 0),
            start(2, 1),
            crash(0),
        ];
        let run = Run::after(FOUR, &steps);
        assert_eq!(
            [0, 1, 2, 3].map(|attempt| phase(&run, attempt)),
            [
                None,
                None,
                Some(Phase::Started(ProcId(1))),
                Some(Phase::Waiting)
            ]
        );
        assert_eq!(
            (run.state.attempts(ITEM), run.state.outcome(ITEM)),
            (4, None)
        );
    }

    #[test]
    fn 状態遷移_effectを残したattempt_なら_止まった処理役の分だけ消え効果は残る() {
        let steps = [
            DISPATCH,
            DISPATCH,
            start(0, 0),
            start(1, 1),
            effect(0),
            effect(1),
            crash(0),
        ];
        let run = Run::after(FOUR, &steps);
        assert_eq!(
            [phase(&run, 0), phase(&run, 1)],
            [None, Some(Phase::Effected(ProcId(1)))]
        );
        assert_eq!(run.state.effects(ITEM), 1);
    }

    #[test]
    fn 状態遷移_ackを返したattempt_なら_止まった処理役の分だけ消え結末は成功のまま() {
        let ack_first = Setup {
            ack: Ack::BeforeEffect,
            ..FOUR
        };
        let steps = [
            DISPATCH,
            DISPATCH,
            start(0, 0),
            start(1, 1),
            ack(0),
            ack(1),
            crash(0),
        ];
        let run = Run::after(ack_first, &steps);
        assert_eq!(
            [phase(&run, 0), phase(&run, 1)],
            [None, Some(Phase::Acked(ProcId(1)))]
        );
        assert_eq!(run.state.outcome(ITEM), Some(Outcome::Succeeded));
    }
}

mod store_fail_は応答中の内容を失い複製の内容を引き継ぐ {
    use slo_kernel::Action::{Dispatch, Replicate, StoreFail, StoreRecover};
    use slo_kernel::{Action, ItemId};

    use super::ITEM;
    use crate::run::{DISPATCH, Nodes, REPLICATE, Run, Setup, WEB, effect, start};

    /// 効果を 2 回残したあと、`steps` を続けたときの効果。
    fn effects(nodes: Nodes, steps: &[Action]) -> u32 {
        let setup = Setup {
            store_failures: 2,
            nodes,
            idempotent: false,
            ..WEB
        };
        let twice = [
            DISPATCH,
            DISPATCH,
            start(0, 0),
            start(1, 1),
            effect(0),
            effect(1),
        ];
        Run::after(setup, &[&twice, steps].concat())
            .state
            .effects(ITEM)
    }

    #[test]
    fn 状態遷移_同期複製_なら_応答を始める前も後も効果が残る() {
        assert_eq!(effects(Nodes::Sync, &[]), 2);
        assert_eq!(effects(Nodes::Sync, &[StoreFail]), 2);
        assert_eq!(effects(Nodes::Sync, &[StoreFail, StoreRecover]), 2);
    }

    #[test]
    fn 状態遷移_非同期で遅れている_なら_効果が消える() {
        assert_eq!(effects(Nodes::Async, &[]), 2);
        assert_eq!(effects(Nodes::Async, &[StoreFail]), 0);
        assert_eq!(effects(Nodes::Async, &[StoreFail, StoreRecover]), 0);
    }

    #[test]
    fn 状態遷移_非同期で追いついた_なら_効果が残る() {
        assert_eq!(effects(Nodes::Async, &[REPLICATE]), 2);
        assert_eq!(effects(Nodes::Async, &[REPLICATE, StoreFail]), 2);
        assert_eq!(
            effects(Nodes::Async, &[REPLICATE, StoreFail, StoreRecover]),
            2
        );
    }

    #[test]
    fn 状態遷移_非同期で別のitemだけが追いついた_なら_追いついたitemの効果だけが残る() {
        let other = ItemId(1);
        let setup = Setup {
            store_failures: 1,
            nodes: Nodes::Async,
            ..WEB
        };
        let steps = [
            DISPATCH,
            Dispatch(other),
            start(0, 0),
            start(1, 1),
            effect(0),
            effect(1),
            Replicate(other),
            StoreFail,
        ];
        let state = Run::after(setup, &steps).state;
        assert_eq!((state.effects(ITEM), state.effects(other)), (0, 1));
    }

    #[test]
    fn 状態遷移_最後のnode_なら_効果が消える() {
        assert_eq!(effects(Nodes::Single, &[]), 2);
        assert_eq!(effects(Nodes::Single, &[StoreFail]), 0);
        assert_eq!(
            effects(Nodes::Sync, &[StoreFail, StoreRecover, StoreFail]),
            0
        );
    }
}

mod guard_が通る手だけを並べても守られる {
    use proptest::prelude::*;
    use slo_kernel::{Action, Outcome, no_duplicate_effect, no_lost_acked_work};

    use crate::run::{Ack, Nodes, Setup};
    use crate::walk::{ITEMS, attempt_ids, config, phase_proc, picks, setups, timings, walk};

    proptest! {
        #![proptest_config(config())]

        #[test]
        fn 性質_任意の手の列_なら_attempt数はmax_attemptsを超えない(setup in setups(), timing in timings(), picks in picks()) {
            for (_, run) in walk(setup, timing, &picks) {
                for item in ITEMS {
                    prop_assert!(run.state.attempts(item) <= setup.max_attempts);
                }
            }
        }

        #[test]
        fn 性質_任意の手の列_なら_一度決まった結末は変わらない(setup in setups(), timing in timings(), picks in picks()) {
            let mut decided = ITEMS.map(|_| None);
            for (action, run) in walk(setup, timing, &picks) {
                let outcomes = ITEMS.map(|item| run.state.outcome(item));
                for (before, after) in decided.into_iter().zip(outcomes) {
                    prop_assert!(before.is_none() || before == after, "{action:?}: {before:?} -> {after:?}");
                }
                decided = outcomes;
            }
        }

        #[test]
        fn 性質_任意の手の列_なら_あきらめたitemはattemptを使い切っている(setup in setups(), timing in timings(), picks in picks()) {
            for (_, run) in walk(setup, timing, &picks) {
                for item in ITEMS {
                    if run.state.outcome(item) == Some(Outcome::GaveUp) {
                        prop_assert_eq!(run.state.attempts(item), setup.max_attempts);
                    }
                }
            }
        }

        #[test]
        fn 性質_任意の手の列_なら_障害の回数は種類ごとの上限を超えない(setup in setups(), timing in timings(), picks in picks()) {
            let (mut crashes, mut store_failures) = (0, 0);
            for (action, _) in walk(setup, timing, &picks) {
                crashes += u32::from(matches!(action, Action::Crash(_)));
                store_failures += u32::from(action == Action::StoreFail);
            }
            prop_assert!(crashes <= setup.crashes && store_failures <= setup.store_failures);
        }

        #[test]
        fn 性質_任意の手の列_なら_止まった処理役はattemptを持たない(setup in setups(), timing in timings(), picks in picks()) {
            let mut crashed = Vec::new();
            for (action, run) in walk(setup, timing, &picks) {
                if let Action::Crash(proc) = action {
                    crashed.push(proc);
                }
                for id in attempt_ids(setup) {
                    let proc = run.state.attempt(id).and_then(|attempt| phase_proc(attempt.phase));
                    prop_assert!(!proc.is_some_and(|proc| crashed.contains(&proc)), "{action:?}: {run:?}");
                }
            }
        }

        #[test]
        fn 性質_冪等かretryなしの任意の手の列_なら_no_duplicate_effect_が成り立つ(setup in setups(), timing in timings(), picks in picks(), idempotent: bool) {
            let setup = if idempotent {
                Setup { idempotent, ..setup }
            } else {
                Setup { max_attempts: 1, ..setup }
            };
            for (action, run) in walk(setup, timing, &picks) {
                prop_assert!(no_duplicate_effect(&run.state), "{action:?}: {run:?}");
            }
        }

        #[test]
        fn 性質_同期複製でeffectが先でstoreの障害が1回までの任意の手の列_なら_no_lost_acked_work_が成り立つ(setup in setups(), timing in timings(), picks in picks(), store_failures in 0..=1_u32) {
            let setup = Setup { nodes: Nodes::Sync, ack: Ack::AfterEffect, store_failures, ..setup };
            for (action, run) in walk(setup, timing, &picks) {
                prop_assert!(no_lost_acked_work(&run.state), "{action:?}: {run:?}");
            }
        }
    }
}

mod guard_が通らない手を渡しても_panic_しない {
    use proptest::prelude::*;
    use proptest::sample::Index;
    use slo_kernel::apply;

    use crate::run::Run;
    use crate::walk::{config, every_action, setups};

    proptest! {
        #![proptest_config(config())]

        #[test]
        fn 性質_guard_を見ない任意の手の列_なら_最後まで適用できる(setup in setups(), picks in prop::collection::vec(any::<Index>(), 0..60)) {
            let mut run = Run::new(setup);
            let actions = every_action(setup);
            for pick in picks {
                apply(&run.stage, &mut run.state, *pick.get(&actions));
            }
        }
    }
}
