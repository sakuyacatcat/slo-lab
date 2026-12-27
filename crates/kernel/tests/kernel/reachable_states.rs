use std::collections::{BTreeSet, VecDeque};

use slo_kernel::{Action, State, Timing, apply, enabled};
use slo_model::Stage;

use crate::run::{ITEM, Run};

/// 探索の打ち切り。どの構成の状態の数より大きい。kernel が壊れて状態が増え続けるときに、テストを終わらせる。
const LIMIT: usize = 10_000;

/// 状態から 1 手で行ける状態。
pub fn successors(
    stage: &Stage,
    state: &State,
    timing: Timing,
    walks: fn(Action) -> bool,
) -> Vec<State> {
    enabled(stage, state, &[ITEM], timing)
        .into_iter()
        .filter(|&action| walks(action))
        .map(|action| {
            let mut next = state.clone();
            apply(stage, &mut next, action);
            next
        })
        .collect()
}

/// 素朴な幅優先探索。Item は 1 個。`walks` が選んだ手だけを通る。
pub fn reachable_states(run: &Run, timing: Timing, walks: fn(Action) -> bool) -> BTreeSet<State> {
    let mut seen = BTreeSet::from([run.state.clone()]);
    let mut queue = VecDeque::from([run.state.clone()]);
    while let Some(state) = queue.pop_front() {
        assert!(seen.len() <= LIMIT, "状態が {LIMIT} を超えた");
        for next in successors(&run.stage, &state, timing, walks) {
            if seen.insert(next.clone()) {
                queue.push_back(next);
            }
        }
    }
    seen
}

/// 期待値は、使い捨てプロトタイプの `count_states.py 100000 5` の出力。
/// プロトタイプは計画の P14 で消した。git の履歴 (commit `14a7900` まで) にある。
mod 状態の数がプロトタイプと同じである {
    use slo_kernel::Timing;

    use super::reachable_states;
    use crate::run::{Ack, Nodes, Run, Setup, WEB};

    fn check(table: &[(&str, Setup, [usize; 2])]) {
        let actual: Vec<_> = table
            .iter()
            .map(|&(label, setup, _)| {
                let count = |timing| reachable_states(&Run::new(setup), timing, |_| true).len();
                (label, [Timing::Spurious, Timing::Timely].map(count))
            })
            .collect();
        let expected: Vec<_> = table.iter().map(|row| (row.0, row.2)).collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn デシジョンテーブル_既定から設定を1つ変えた構成_なら_プロトタイプの数と一致する() {
        check(&[
            ("既定", WEB, [276, 63]),
            (
                "retry の上限 1",
                Setup {
                    max_attempts: 1,
                    ..WEB
                },
                [65, 42],
            ),
            (
                "retry の上限 3",
                Setup {
                    max_attempts: 3,
                    ..WEB
                },
                [864, 63],
            ),
            ("処理役 1 台", Setup { replicas: 1, ..WEB }, [42, 12]),
            ("処理役 2 台", Setup { replicas: 2, ..WEB }, [123, 33]),
            (
                "複製なし",
                Setup {
                    nodes: Nodes::Single,
                    ..WEB
                },
                [276, 63],
            ),
            (
                "非同期複製",
                Setup {
                    nodes: Nodes::Async,
                    ..WEB
                },
                [452, 97],
            ),
            (
                "冪等なし",
                Setup {
                    idempotent: false,
                    ..WEB
                },
                [297, 72],
            ),
            (
                "effect の前に ack",
                Setup {
                    ack: Ack::BeforeEffect,
                    ..WEB
                },
                [282, 54],
            ),
            (
                "Store の障害 1 回",
                Setup {
                    store_failures: 1,
                    ..WEB
                },
                [828, 189],
            ),
        ]);
    }

    #[test]
    fn デシジョンテーブル_重い設定をすべて重ねた構成_なら_プロトタイプの数と一致する() {
        let heaviest = |size| Setup {
            max_attempts: size,
            replicas: size,
            crashes: size,
            store_failures: 2,
            nodes: Nodes::Async,
            idempotent: false,
            ack: Ack::AfterEffect,
        };
        check(&[
            ("retry の上限 2、処理役 2 台", heaviest(2), [871, 254]),
            ("retry の上限 3、処理役 3 台", heaviest(3), [9_105, 935]),
        ]);
    }
}
