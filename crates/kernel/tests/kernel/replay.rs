use slo_kernel::{Action, Timing, all_done};

use crate::reachable_states::reachable_states;
use crate::run::{ITEM, Run, Setup};

/// 手を 1 つずつ適用し、初期状態から順に、状態ごとの性質の真偽を返す。
fn replay(setup: Setup, timing: Timing, steps: &[Action], holds: fn(&Run) -> bool) -> Vec<bool> {
    let mut run = Run::new(setup);
    let mut verdicts = vec![holds(&run)];
    for &step in steps {
        run.step(step, timing);
        verdicts.push(holds(&run));
    }
    verdicts
}

/// 性質は最後の手で初めて破れる。
fn assert_broken_by_last(verdicts: &[bool]) {
    let (last, before) = verdicts.split_last().expect("初期状態がある");
    assert!(before.iter().all(|&holds| holds), "{verdicts:?}");
    assert!(!last, "{verdicts:?}");
}

/// それ以上の障害なしで、全 Item が成功し effect が残っている状態へ行けるか。
fn completable(run: &Run) -> bool {
    reachable_states(run, Timing::Timely, |action| !action.is_fault())
        .iter()
        .any(|state| all_done(state, &[ITEM]))
}

mod 判定表の反例は全手が_guard_を通り最後の手で性質を破る {
    use slo_kernel::Action::{StoreFail, StoreRecover};
    use slo_kernel::{Timing, no_duplicate_effect, no_lost_acked_work};

    use super::{assert_broken_by_last, completable, replay};
    use crate::run::{Ack, DISPATCH, Nodes, Run, Setup, WEB, ack, crash, effect, start};

    /// 判定表の前提。処理役 2 台、crash 1 回まで。
    const BASE: Setup = Setup { replicas: 2, ..WEB };
    const SINGLE: Setup = Setup {
        nodes: Nodes::Single,
        store_failures: 1,
        ..BASE
    };
    const ASYNC: Setup = Setup {
        nodes: Nodes::Async,
        store_failures: 1,
        ..BASE
    };
    const SYNC_TWO_FAILURES: Setup = Setup {
        store_failures: 2,
        ..BASE
    };
    const ACK_FIRST: Setup = Setup {
        ack: Ack::BeforeEffect,
        ..BASE
    };

    fn breaks_no_duplicate_effect(setup: Setup, steps: &[slo_kernel::Action]) {
        assert_broken_by_last(&replay(setup, Timing::Spurious, steps, |run: &Run| {
            no_duplicate_effect(&run.state)
        }));
    }

    fn breaks_no_lost_acked_work(setup: Setup, steps: &[slo_kernel::Action]) {
        assert_broken_by_last(&replay(setup, Timing::Spurious, steps, |run: &Run| {
            no_lost_acked_work(&run.state)
        }));
    }

    fn breaks_always_completable(setup: Setup, steps: &[slo_kernel::Action]) {
        assert_broken_by_last(&replay(setup, Timing::Timely, steps, completable));
    }

    #[test]
    fn 状態遷移_retryなしの3手_なら_完了できなくなる() {
        let setup = Setup {
            max_attempts: 1,
            idempotent: false,
            ..BASE
        };
        breaks_always_completable(setup, &[DISPATCH, start(0, 0), crash(0)]);
    }

    #[test]
    fn 状態遷移_冪等なしの6手_なら_効果が重複する() {
        let setup = Setup {
            idempotent: false,
            ..BASE
        };
        let steps = [
            DISPATCH,
            DISPATCH,
            start(0, 0),
            effect(0),
            start(1, 0),
            effect(1),
        ];
        breaks_no_duplicate_effect(setup, &steps);
    }

    #[test]
    fn 状態遷移_処理役1台の1手_なら_完了できなくなる() {
        breaks_always_completable(
            Setup {
                replicas: 1,
                ..BASE
            },
            &[crash(0)],
        );
    }

    #[test]
    fn 状態遷移_store1台の5手_なら_ackした仕事を失う() {
        breaks_no_lost_acked_work(
            SINGLE,
            &[DISPATCH, start(0, 0), effect(0), ack(0), StoreFail],
        );
    }

    #[test]
    fn 状態遷移_store1台の1手_なら_完了できなくなる() {
        breaks_always_completable(SINGLE, &[StoreFail]);
    }

    #[test]
    fn 状態遷移_非同期複製の5手_なら_ackした仕事を失う() {
        breaks_no_lost_acked_work(
            ASYNC,
            &[DISPATCH, start(0, 0), effect(0), ack(0), StoreFail],
        );
    }

    #[test]
    fn 状態遷移_非同期複製の4手_なら_完了できなくなる() {
        breaks_always_completable(ASYNC, &[DISPATCH, start(0, 0), effect(0), StoreFail]);
    }

    #[test]
    fn 状態遷移_同期複製で障害2回の7手_なら_ackした仕事を失う() {
        let steps = [
            DISPATCH,
            start(0, 0),
            effect(0),
            ack(0),
            StoreFail,
            StoreRecover,
            StoreFail,
        ];
        breaks_no_lost_acked_work(SYNC_TWO_FAILURES, &steps);
    }

    #[test]
    fn 状態遷移_同期複製で障害2回の3手_なら_完了できなくなる() {
        breaks_always_completable(SYNC_TWO_FAILURES, &[StoreFail, StoreRecover, StoreFail]);
    }

    #[test]
    fn 状態遷移_effectの前にackする4手_なら_ackした仕事を失い完了できなくなる() {
        let steps = [DISPATCH, start(0, 0), ack(0), crash(0)];
        breaks_no_lost_acked_work(ACK_FIRST, &steps);
        breaks_always_completable(ACK_FIRST, &steps);
    }
}

mod 判定表で違反のない構成は到達できるどの状態でも性質を保つ {
    use slo_kernel::{Timing, no_duplicate_effect, no_lost_acked_work};

    use super::completable;
    use crate::reachable_states::reachable_states;
    use crate::run::{Run, Setup, WEB};

    #[test]
    fn デシジョンテーブル_冪等で同期複製の構成とstoreの障害の回数_なら_1回まで3つの性質が成り立つ()
    {
        for store_failures in [0, 1] {
            let run = Run::new(Setup {
                replicas: 2,
                store_failures,
                ..WEB
            });
            for state in reachable_states(&run, Timing::Spurious, |_| true) {
                assert!(
                    no_duplicate_effect(&state) && no_lost_acked_work(&state),
                    "{state:?}"
                );
            }
            for state in reachable_states(&run, Timing::Timely, |_| true) {
                let run = Run { state, ..run };
                assert!(completable(&run), "{run:?}");
            }
        }
    }
}
