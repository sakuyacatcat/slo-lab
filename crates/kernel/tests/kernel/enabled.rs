mod guard_が通る手をすべて並べそれ以外を並べない {
    use proptest::prelude::*;
    use slo_kernel::Action::{StoreFail, StoreRecover};
    use slo_kernel::{Action, Timing, enabled};

    use crate::run::{DISPATCH, GIVE_UP, ITEM, Run, Setup, WEB, ack, crash, effect, start};
    use crate::walk::{ITEMS, config, every_action, picks, setups, timings, walk};

    fn sorted(mut actions: Vec<Action>) -> Vec<Action> {
        actions.sort_by_key(|action| format!("{action:?}"));
        actions
    }

    #[test]
    fn デシジョンテーブル_状態とtimingの組_なら_通る手だけを並べる() {
        let setup = Setup {
            replicas: 2,
            store_failures: 1,
            ..WEB
        };
        let faults = [crash(0), crash(1), StoreFail];
        for (steps, timing, others) in [
            (vec![], Timing::Spurious, vec![DISPATCH]),
            (
                vec![DISPATCH],
                Timing::Spurious,
                vec![DISPATCH, start(0, 0), start(0, 1)],
            ),
            (
                vec![DISPATCH],
                Timing::Timely,
                vec![start(0, 0), start(0, 1)],
            ),
            (vec![DISPATCH, start(0, 0)], Timing::Timely, vec![effect(0)]),
            (
                vec![DISPATCH, start(0, 0), effect(0)],
                Timing::Timely,
                vec![ack(0)],
            ),
            (
                vec![DISPATCH, DISPATCH, start(0, 0), start(1, 0)],
                Timing::Spurious,
                vec![GIVE_UP, effect(0), effect(1)],
            ),
        ] {
            let run = Run::after(setup, &steps);
            let actual = enabled(&run.stage, &run.state, &[ITEM], timing);
            assert_eq!(
                sorted(actual),
                sorted([others, faults.to_vec()].concat()),
                "{steps:?}"
            );
        }
    }

    #[test]
    fn 同値分割_storeが引き継ぐ途中で処理役の障害を使い切った_なら_復帰と再送だけを並べる() {
        let setup = Setup {
            store_failures: 1,
            ..WEB
        };
        let run = Run::after(setup, &[DISPATCH, start(0, 0), crash(0), StoreFail]);
        let actual = enabled(&run.stage, &run.state, &[ITEM], Timing::Timely);
        assert_eq!(sorted(actual), sorted(vec![DISPATCH, StoreRecover]));
    }

    proptest! {
        #![proptest_config(config())]

        #[test]
        fn 性質_到達できる任意の状態_なら_guard_が通る手の全体と一致する(setup in setups(), timing in timings(), picks in picks()) {
            for (_, run) in walk(setup, timing, &picks) {
                let allowed = every_action(setup).into_iter().filter(|&action| run.allows(action, timing));
                let actual = enabled(&run.stage, &run.state, &ITEMS, timing);
                prop_assert_eq!(sorted(actual), sorted(allowed.collect()));
            }
        }

        #[test]
        fn 性質_到達できる任意の状態_なら_timely_で通る手は_spurious_でも通る(setup in setups(), timing in timings(), picks in picks()) {
            for (_, run) in walk(setup, timing, &picks) {
                for action in enabled(&run.stage, &run.state, &ITEMS, Timing::Timely) {
                    prop_assert!(run.allows(action, Timing::Spurious), "{action:?}: {run:?}");
                }
            }
        }
    }
}
