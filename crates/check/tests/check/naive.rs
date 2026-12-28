//! 素朴な全探索。手順も番号も持たず、状態の集合だけで判定する。
//!
//! 処理役の番号の付け替えで移り合う状態も、別の状態として全部訪れる。手も、処理役ごとに全部試す。
//! checker は移り合う状態を 1 つにまとめて調べる (ADR-0045)。まとめても答えが変わらないことを、ここと突き合わせて確かめる。

use std::collections::BTreeSet;

use slo_kernel::{
    Action, ItemId, State, Timing, all_done, apply, enabled, no_duplicate_effect,
    no_lost_acked_work,
};
use slo_model::Stage;

use crate::setup::Setup;
use crate::verdict::Verdict;

/// 状態の数の上限。どの構成の状態の数より大きい。kernel が壊れて状態が増え続けるときに、テストを終わらせる。
const LIMIT: usize = 200_000;

/// `start` から 0 手、1 手、2 手と、初めて着く手数ごとに状態を分ける。`walks` が選んだ手だけを通る。
pub fn layers(
    stage: &Stage,
    start: &State,
    items: &[ItemId],
    timing: Timing,
    walks: fn(Action) -> bool,
) -> Vec<BTreeSet<State>> {
    let mut seen = BTreeSet::from([start.clone()]);
    let mut layers = vec![seen.clone()];
    while let Some(last) = layers.last().filter(|last| !last.is_empty()) {
        assert!(seen.len() <= LIMIT, "状態が {LIMIT} を超えた");
        let mut next = BTreeSet::new();
        for state in last {
            for action in enabled(stage, state, items, timing) {
                if walks(action) {
                    let mut reached = state.clone();
                    apply(stage, &mut reached, action);
                    if seen.insert(reached.clone()) {
                        next.insert(reached);
                    }
                }
            }
        }
        layers.push(next);
    }
    layers
}

/// それ以上の障害なしで、全 Item が成功し effect が残っている状態へ行けるか。
pub fn completable(stage: &Stage, state: &State, items: &[ItemId]) -> bool {
    layers(stage, state, items, Timing::Timely, |action| {
        !action.is_fault()
    })
    .iter()
    .flatten()
    .any(|state| all_done(state, items))
}

pub fn verdicts(setup: Setup, items: &[ItemId]) -> [Verdict; 3] {
    let (stage, initial) = setup.initial();
    let all = |timing| layers(&stage, &initial, items, timing, |_| true);
    let (spurious, timely) = (all(Timing::Spurious), all(Timing::Timely));
    [
        first_broken(&spurious, no_duplicate_effect),
        first_broken(&spurious, no_lost_acked_work),
        first_broken(&timely, |state| completable(&stage, state, items)),
    ]
}

/// 処理役の番号の付け替えで移り合う状態を 1 つと数えた、状態の数。
pub fn count(layers: &[BTreeSet<State>]) -> usize {
    let canonical: BTreeSet<_> = layers.iter().flatten().map(State::canonical).collect();
    canonical.len()
}

fn first_broken(layers: &[BTreeSet<State>], holds: impl Fn(&State) -> bool) -> Verdict {
    let states = count(layers);
    layers
        .iter()
        .position(|layer| !layer.iter().all(&holds))
        .map_or_else(
            || Verdict::Holds(states.try_into().expect("LIMIT 以下")),
            Verdict::Violated,
        )
}
