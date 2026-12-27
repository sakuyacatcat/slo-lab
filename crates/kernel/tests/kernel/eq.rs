mod attempt_の番号だけが違う状態は等しくほかが違えば等しくない {
    use std::collections::BTreeSet;

    use slo_kernel::{State, Timing};

    use crate::reachable_states::{reachable_states, successors};
    use crate::run::{DISPATCH, Nodes, Run, Setup, WEB, crash, start};

    #[test]
    fn 同値分割_処理役に渡したattemptの番号だけが違う_なら_等しい() {
        let first = Run::after(WEB, &[DISPATCH, DISPATCH, start(0, 0)]).state;
        let second = Run::after(WEB, &[DISPATCH, DISPATCH, start(1, 0)]).state;
        assert_eq!(first, second);
    }

    #[test]
    fn 同値分割_attemptを渡した処理役が違う_なら_等しくない() {
        let first = Run::after(WEB, &[DISPATCH, start(0, 0)]).state;
        let second = Run::after(WEB, &[DISPATCH, start(0, 1)]).state;
        assert_ne!(first, second);
    }

    #[test]
    fn 同値分割_止まった処理役が違う_なら_等しくない() {
        assert_ne!(
            Run::after(WEB, &[crash(0)]).state,
            Run::after(WEB, &[crash(1)]).state
        );
    }

    #[test]
    fn 性質_到達できる等しい2つの状態_なら_1手で行ける状態の集まりも等しい() {
        let run = Run::new(Setup {
            store_failures: 1,
            nodes: Nodes::Async,
            idempotent: false,
            ..WEB
        });
        let next = |state: &State| successors(&run.stage, state, Timing::Spurious, |_| true);
        let states = reachable_states(&run, Timing::Spurious, |_| true);
        for reached in states.iter().flat_map(next) {
            let known = states.get(&reached).expect("到達した状態");
            let sets = [known, &reached].map(|state| BTreeSet::from_iter(next(state)));
            assert_eq!(sets[0], sets[1], "{known:?} と {reached:?}");
        }
    }
}
