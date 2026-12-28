//! 処理役の番号の付け替え。検査器は、付け替えで移り合う状態を 1 つにまとめて調べる (ADR-0045)。
//! ここでは、まとめても答えが変わらない根拠を、到達できるすべての状態と、すべての並べ替えで確かめる。

use slo_kernel::{Action, AttemptId, ProcId, State, Timing};

use crate::reachable_states::reachable_states;
use crate::run::{Ack, ITEM, Nodes, Run, Setup, WEB};

/// 処理役 3 台。停止を 2 回まで、Store の障害を 1 回まで起こす。3 回まで届ける。
/// attempt を持つ処理役、止まった処理役、何も持たない処理役が、同時に現れる。
const BUSY: Setup = Setup {
    max_attempts: 3,
    replicas: 3,
    crashes: 2,
    store_failures: 1,
    nodes: Nodes::Async,
    idempotent: false,
    ack: Ack::AfterEffect,
};

/// `BUSY` で、ack を effect の前に返す。`Acked` の attempt が現れる。
const ACK_FIRST: Setup = Setup {
    ack: Ack::BeforeEffect,
    ..BUSY
};

const SETUPS: [Setup; 3] = [WEB, BUSY, ACK_FIRST];
const TIMINGS: [Timing; 2] = [Timing::Spurious, Timing::Timely];

/// 3 台の並べ替えのすべて。
const PERMUTATIONS: [[u32; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

fn rename(to: [u32; 3]) -> impl Fn(ProcId) -> ProcId {
    move |proc| {
        let index = usize::try_from(proc.0).expect("usize に収まる");
        ProcId(to[index])
    }
}

fn renamed(action: Action, to: [u32; 3]) -> Action {
    match action {
        Action::Start(id, proc) => Action::Start(id, rename(to)(proc)),
        Action::Crash(proc) => Action::Crash(rename(to)(proc)),
        other => other,
    }
}

/// 通らない手も含めた、手のすべて。attempt の番号は、届ける回数の上限より 1 つ多くまで。
fn all_actions() -> Vec<Action> {
    let procs = || (0..3).map(ProcId);
    let attempts = || (0..4).map(AttemptId);
    let mut actions = vec![
        Action::Dispatch(ITEM),
        Action::GiveUp(ITEM),
        Action::Replicate(ITEM),
        Action::StoreFail,
        Action::StoreRecover,
    ];
    actions.extend(procs().map(Action::Crash));
    for id in attempts() {
        actions.extend([Action::Effect(id), Action::Ack(id)]);
        actions.extend(procs().map(|proc| Action::Start(id, proc)));
    }
    actions
}

/// 構成と timing ごとの、到達できるすべての状態。
fn each_reachable(mut check: impl FnMut(&Run, Timing, &State)) {
    for setup in SETUPS {
        let run = Run::new(setup);
        for timing in TIMINGS {
            for state in reachable_states(&run, timing, |_| true) {
                check(&run, timing, &state);
            }
        }
    }
}

mod renamed {
    mod 処理役の番号を付け替えた状態からは_付け替えた手で_付け替えた状態へ進む {
        use slo_kernel::{all_done, apply, guard, no_duplicate_effect, no_lost_acked_work};

        use crate::run::ITEM;
        use crate::symmetry::{PERMUTATIONS, all_actions, each_reachable, rename, renamed};

        /// 検査器が状態をまとめてよい根拠の 1 つ目。番号の付け替えは、手の通る通らないを変えない。
        #[test]
        fn 性質_到達できるすべての状態とすべての並べ替えとすべての手_なら_付け替えても通る通らないは同じ()
         {
            let actions = all_actions();
            each_reachable(|run, timing, state| {
                for to in PERMUTATIONS {
                    let moved = state.renamed(rename(to));
                    for &action in &actions {
                        assert_eq!(
                            guard(&run.stage, &moved, renamed(action, to), timing),
                            guard(&run.stage, state, action, timing),
                            "{action:?} {to:?} {state:?}"
                        );
                    }
                }
            });
        }

        /// 根拠の 2 つ目。付け替えてから進めても、進めてから付け替えても、同じ状態になる。
        #[test]
        fn 性質_到達できるすべての状態とすべての並べ替えと通る手_なら_付け替えてから進めた状態と進めてから付け替えた状態は等しい()
         {
            let actions = all_actions();
            each_reachable(|run, timing, state| {
                for &action in &actions {
                    if !guard(&run.stage, state, action, timing) {
                        continue;
                    }
                    let mut next = state.clone();
                    apply(&run.stage, &mut next, action);
                    for to in PERMUTATIONS {
                        let mut moved = state.renamed(rename(to));
                        apply(&run.stage, &mut moved, renamed(action, to));
                        assert_eq!(
                            moved,
                            next.renamed(rename(to)),
                            "{action:?} {to:?} {state:?}"
                        );
                    }
                }
            });
        }

        /// 根拠の 3 つ目。性質は、処理役の番号を読まない。
        #[test]
        fn 性質_到達できるすべての状態とすべての並べ替え_なら_3つの性質の成り立ちは付け替えても同じ()
         {
            each_reachable(|_, _, state| {
                for to in PERMUTATIONS {
                    let moved = state.renamed(rename(to));
                    assert_eq!(no_duplicate_effect(&moved), no_duplicate_effect(state));
                    assert_eq!(no_lost_acked_work(&moved), no_lost_acked_work(state));
                    assert_eq!(all_done(&moved, &[ITEM]), all_done(state, &[ITEM]));
                }
            });
        }

        #[test]
        fn 同値分割_処理役0が持つattemptと止まった処理役1を_0と1の入れ替えで付け替える_なら_処理役1が持ち処理役0が止まっている()
         {
            use slo_kernel::{AttemptId, Phase, ProcId};

            use crate::run::{DISPATCH, Run, WEB, crash, start};

            let run = Run::after(WEB, &[DISPATCH, start(0, 0), crash(1)]);
            let moved = run.state.renamed(rename([1, 0, 2]));
            assert_eq!(
                moved.attempt(AttemptId(0)).map(|attempt| attempt.phase),
                Some(Phase::Started(ProcId(1)))
            );
            let expected = Run::after(WEB, &[DISPATCH, start(0, 1), crash(0)]);
            assert_eq!(moved, expected.state);
            assert_ne!(moved, run.state);
        }
    }
}

mod canonical {
    mod 処理役の番号の付け替えで移り合う状態に_同じ代表を返す {
        use std::collections::BTreeSet;

        use crate::run::{DISPATCH, Run, WEB, crash, effect, start};
        use crate::symmetry::{PERMUTATIONS, each_reachable, rename};

        #[test]
        fn 性質_到達できるすべての状態とすべての並べ替え_なら_付け替えた状態の代表は元の状態の代表と等しい()
         {
            each_reachable(|_, _, state| {
                let canonical = state.canonical();
                for to in PERMUTATIONS {
                    assert_eq!(
                        state.renamed(rename(to)).canonical(),
                        canonical,
                        "{to:?} {state:?}"
                    );
                }
            });
        }

        /// 代表は、元の状態を付け替えたものである。別の状態とまとめることはない。
        #[test]
        fn 性質_到達できるすべての状態_なら_代表は元の状態をどれかの並べ替えで付け替えた状態で_代表の代表は代表()
         {
            each_reachable(|_, _, state| {
                let canonical = state.canonical();
                assert!(
                    PERMUTATIONS
                        .iter()
                        .any(|&to| state.renamed(rename(to)) == canonical),
                    "{state:?}"
                );
                assert_eq!(canonical.canonical(), canonical);
            });
        }

        /// 代表の数は、移り合う状態の組の数である。組は、並べ替えを総当たりして数える。
        #[test]
        fn 性質_到達できるすべての状態_なら_代表の数は総当たりで数えた組の数と等しい() {
            use crate::reachable_states::reachable_states;
            use crate::symmetry::{SETUPS, TIMINGS};

            for setup in SETUPS {
                let run = Run::new(setup);
                for timing in TIMINGS {
                    let states = reachable_states(&run, timing, |_| true);
                    let canonical: BTreeSet<_> =
                        states.iter().map(|state| state.canonical()).collect();
                    // 組の中でいちばん小さい状態を、組の名前にする。
                    let orbits: BTreeSet<_> = states
                        .iter()
                        .map(|state| {
                            PERMUTATIONS
                                .iter()
                                .map(|&to| state.renamed(rename(to)))
                                .min()
                                .expect("並べ替えは 6 つある")
                        })
                        .collect();
                    assert_eq!(canonical.len(), orbits.len(), "{setup:?} {timing:?}");
                    assert!(canonical.len() < states.len(), "{setup:?} {timing:?}");
                }
            }
        }

        /// attempt を持つ処理役を 0 から、止まった処理役をその次に並べる。
        #[test]
        fn 同値分割_処理役2がattemptを持ち処理役0が止まっている_なら_代表では処理役0が持ち処理役1が止まっている()
         {
            let run = Run::after(WEB, &[DISPATCH, start(0, 2), crash(0)]);
            let expected = Run::after(WEB, &[DISPATCH, start(0, 0), crash(1)]);
            assert_eq!(run.state.canonical(), expected.state);
            assert_ne!(run.state, expected.state);
        }

        /// 持っている attempt の並びの小さい処理役を、先に並べる。effect を済ませた attempt は、始めただけの attempt よりあとである。
        #[test]
        fn 同値分割_処理役0が_effect_を済ませ処理役1が始めただけ_なら_代表では処理役0が始めただけで処理役1が_effect_を済ませている()
         {
            let steps = |first: u32, second: u32| {
                [
                    DISPATCH,
                    DISPATCH,
                    start(0, first),
                    start(1, second),
                    effect(0),
                ]
            };
            let run = Run::after(WEB, &steps(0, 1));
            let expected = Run::after(WEB, &steps(1, 0));
            assert_eq!(run.state.canonical(), expected.state);
            assert_ne!(run.state, expected.state);
            assert_eq!(expected.state.canonical(), expected.state);
        }
    }
}

mod key {
    mod 代表が等しい状態にだけ_等しい鍵を返す {
        use std::collections::BTreeMap;

        use slo_kernel::AttemptId;

        use crate::reachable_states::reachable_states;
        use crate::run::{DISPATCH, Run, WEB, crash, start};
        use crate::symmetry::{PERMUTATIONS, SETUPS, TIMINGS, each_reachable, rename};

        /// 検査器は、訪れた状態を鍵で覚える。鍵の分け方が代表の分け方と違うと、別の状態をまとめるか、同じ状態を 2 度数える。
        #[test]
        fn 性質_到達できるすべての状態_なら_鍵の分け方は代表の分け方と同じ() {
            for setup in SETUPS {
                let run = Run::new(setup);
                for timing in TIMINGS {
                    let mut key_of = BTreeMap::new();
                    let mut canonical_of = BTreeMap::new();
                    for state in reachable_states(&run, timing, |_| true) {
                        let (canonical, key) = (state.canonical(), state.key());
                        // 同じ代表には同じ鍵、同じ鍵には同じ代表。
                        assert_eq!(key_of.entry(canonical.clone()).or_insert(key.clone()), &key);
                        assert_eq!(
                            canonical_of.entry(key).or_insert(canonical.clone()),
                            &canonical
                        );
                    }
                    assert_eq!(key_of.len(), canonical_of.len());
                }
            }
        }

        #[test]
        fn 性質_到達できるすべての状態とすべての並べ替え_なら_付け替えた状態の鍵は元の状態の鍵と等しい()
         {
            each_reachable(|_, _, state| {
                let key = state.key();
                for to in PERMUTATIONS {
                    assert_eq!(state.renamed(rename(to)).key(), key, "{to:?} {state:?}");
                }
            });
        }

        /// 鍵は attempt の番号を持たない。状態の比較も、番号を見ない (ADR-0024)。
        #[test]
        fn 同値分割_2つ届けて片方を処理役に渡す_渡したattemptの番号だけが違う_なら_鍵は等しい() {
            let first = Run::after(WEB, &[DISPATCH, DISPATCH, start(0, 0)]);
            let second = Run::after(WEB, &[DISPATCH, DISPATCH, start(1, 0)]);
            assert!(first.state.attempt(AttemptId(0)) != second.state.attempt(AttemptId(0)));
            assert_eq!(first.state.key(), second.state.key());
        }

        /// 鍵が持つのは、止まった処理役の台数である。止まった台数が違えば、鍵も違う。
        #[test]
        fn デシジョンテーブル_止まった処理役が0台_1台_別の1台_なら_0台と1台の鍵は違い1台どうしの鍵は等しい()
         {
            use crate::run::Setup;

            let two = Setup { crashes: 2, ..WEB };
            let none = Run::after(two, &[DISPATCH]);
            let one = Run::after(two, &[DISPATCH, crash(0)]);
            let other = Run::after(two, &[DISPATCH, crash(2)]);
            let both = Run::after(two, &[DISPATCH, crash(0), crash(2)]);
            assert_eq!(one.state.key(), other.state.key());
            assert_ne!(none.state.key(), one.state.key());
            assert_ne!(one.state.key(), both.state.key());
        }
    }
}

mod representatives {
    mod 番号の付け替えで移り合う手から_1つずつを選ぶ {
        use std::collections::BTreeSet;

        use slo_kernel::{Action, ProcId, State, Timing, apply, enabled, representatives};
        use slo_model::Stage;

        use crate::run::{DISPATCH, ITEM, Run, Setup, WEB, crash, start};
        use crate::symmetry::each_reachable;

        fn after(stage: &Stage, state: &State, action: Action) -> State {
            let mut next = state.clone();
            apply(stage, &mut next, action);
            next.canonical()
        }

        /// 選んだ手だけを進めても、行き先の組は 1 つも減らない。
        #[test]
        fn 性質_到達できるすべての状態_なら_選んだ手の行き先の代表は_すべての手の行き先の代表と同じ集合()
         {
            each_reachable(|run, timing, state| {
                let reach = |actions: Vec<Action>| -> BTreeSet<State> {
                    actions
                        .into_iter()
                        .map(|action| after(&run.stage, state, action))
                        .collect()
                };
                assert_eq!(
                    reach(representatives(&run.stage, state, &[ITEM], timing)),
                    reach(enabled(&run.stage, state, &[ITEM], timing)),
                    "{state:?}"
                );
            });
        }

        /// 順は `enabled` と同じ。検査器は、この順で最初に見つけた反例を返す。
        #[test]
        fn 性質_到達できるすべての状態_なら_選んだ手は_enabled_の手から順を変えずに抜き出したもの()
        {
            each_reachable(|run, timing, state| {
                let all = enabled(&run.stage, state, &[ITEM], timing);
                let chosen = representatives(&run.stage, state, &[ITEM], timing);
                let mut rest = all.iter();
                for action in &chosen {
                    assert!(rest.any(|other| other == action), "{action:?} {state:?}");
                }
            });
        }

        /// 何も持たない処理役からは、番号のいちばん小さい 1 台だけを使う。
        #[test]
        fn デシジョンテーブル_3台とも何も持たない_処理役1だけが持つ_処理役0が止まっている_なら_使う処理役は_0_と_0と1_と_1()
         {
            let procs = |steps: &[Action]| -> Vec<u32> {
                let run = Run::after(WEB, steps);
                representatives(&run.stage, &run.state, &[ITEM], Timing::Spurious)
                    .into_iter()
                    .filter_map(|action| match action {
                        Action::Crash(ProcId(proc)) => Some(proc),
                        _ => None,
                    })
                    .collect()
            };
            assert_eq!(procs(&[DISPATCH]), [0]);
            assert_eq!(procs(&[DISPATCH, start(0, 1)]), [0, 1]);
            // 停止は 1 回までなので、2 回まで起こせる構成で確かめる。
            let run = Run::after(Setup { crashes: 2, ..WEB }, &[DISPATCH, crash(0)]);
            let chosen = representatives(&run.stage, &run.state, &[ITEM], Timing::Spurious);
            assert_eq!(chosen, [DISPATCH, start(0, 1), crash(1)]);
        }

        /// 並べる手の数は、台数によらない。
        #[test]
        fn デシジョンテーブル_処理役が3台_1000台_なら_選んだ手は同じで_enabled_の手は台数に比例する()
         {
            let chosen = |replicas| {
                let run = Run::after(
                    Setup { replicas, ..WEB },
                    &[DISPATCH, start(0, 0), DISPATCH],
                );
                (
                    representatives(&run.stage, &run.state, &[ITEM], Timing::Spurious),
                    enabled(&run.stage, &run.state, &[ITEM], Timing::Spurious).len(),
                )
            };
            let (few, all_of_few) = chosen(3);
            let (many, all_of_many) = chosen(1_000);
            assert_eq!(few, many);
            // 届ける、effect、処理役ごとの停止、2 つ目の attempt を処理役ごとに始める。
            assert_eq!((all_of_few, all_of_many), (2 + 3 + 3, 2 + 1_000 + 1_000));
            assert_eq!(few.len(), 2 + 2 + 2);
        }

        /// 処理役が全部止まっていれば、何も持たない処理役はいない。
        #[test]
        fn 境界値_1台の構成でその1台が止まっている_なら_処理役を使う手はない() {
            let run = Run::after(Setup { replicas: 1, ..WEB }, &[DISPATCH, crash(0)]);
            let chosen = representatives(&run.stage, &run.state, &[ITEM], Timing::Spurious);
            assert_eq!(chosen, [DISPATCH]);
        }
    }
}
