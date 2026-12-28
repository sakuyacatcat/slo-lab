use std::collections::{BTreeMap, BTreeSet};

use slo_kernel::all_done;

use crate::outcome::{CheckOutcome, StateLimit};
use crate::search::{Node, Search, System, Visited};

/// `AG EF done`。到達できるどの状態からも、それ以上の障害なしで完了できるかを調べる。
///
/// 「この状態からは完了できない」と言えるのは、そこから障害なしで行ける状態をすべて訪れたあとである。
/// 初期状態から近い順に、完了できるかを決めきってから次の状態へ進む。そのため、最初の違反が最短になる。
pub(crate) fn check(system: &System, limit: StateLimit) -> CheckOutcome {
    let mut search = Search::new(system, limit);
    let mut completion = Completion::default();
    while let Some(node) = search.pop() {
        match completion.possible_from(&node, system, &mut search.visited) {
            Some(true) => search.expand(&node),
            Some(false) => {
                return CheckOutcome::Violated {
                    bounds: system.bounds,
                    trace: node.trace(),
                };
            }
            None => break,
        }
    }
    search.unviolated()
}

/// 状態ごとの、障害なしで完了できるかどうか。
#[derive(Default)]
struct Completion {
    /// 決まった状態。
    decided: BTreeSet<u32>,
    /// `decided` のうち、完了できる状態。
    possible: BTreeSet<u32>,
}

impl Completion {
    /// 状態の数の上限のために決めきれなければ `None`。そのあとは呼べない。
    fn possible_from(
        &mut self,
        start: &Node,
        system: &System,
        visited: &mut Visited,
    ) -> Option<bool> {
        let mut pending = vec![(start.id, start.state.clone())];
        let mut before: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut newly_possible = Vec::new();
        while let Some((id, state)) = pending.pop() {
            if !self.decided.insert(id) {
                continue;
            }
            if all_done(&state, system.items) {
                newly_possible.push(id);
            }
            for action in system.enabled(&state) {
                if action.is_fault() {
                    continue;
                }
                let next = system.after(&state, action);
                let next_id = visited.visit(&next)?;
                if self.possible.contains(&next_id) {
                    newly_possible.push(id);
                }
                before.entry(next_id).or_default().push(id);
                if !self.decided.contains(&next_id) {
                    pending.push((next_id, next));
                }
            }
        }
        // 完了できる状態から、手を逆向きにたどる。
        while let Some(id) = newly_possible.pop() {
            if self.possible.insert(id) {
                newly_possible.extend(before.remove(&id).into_iter().flatten());
            }
        }
        Some(self.possible.contains(&start.id))
    }
}
