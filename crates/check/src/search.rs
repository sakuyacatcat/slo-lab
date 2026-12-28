use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::iter;
use std::rc::Rc;

use slo_kernel::{Action, ItemId, State, Timing, apply, representatives};
use slo_model::{FaultBounds, Stage};

use crate::outcome::{CheckOutcome, StateLimit};

/// 調べる対象。
pub(crate) struct System<'a> {
    pub(crate) stage: &'a Stage,
    pub(crate) bounds: FaultBounds,
    pub(crate) items: &'a [ItemId],
    pub(crate) timing: Timing,
}

impl System<'_> {
    /// この状態から調べる手。処理役の番号の付け替えで移り合う手からは、1 つだけを調べる (ADR-0045)。
    pub(crate) fn enabled(&self, state: &State) -> Vec<Action> {
        representatives(self.stage, state, self.items, self.timing)
    }

    pub(crate) fn after(&self, state: &State, action: Action) -> Rc<State> {
        let mut next = state.clone();
        apply(self.stage, &mut next, action);
        Rc::new(next)
    }
}

/// 訪れた状態と、その番号。
///
/// 処理役の番号の付け替えで移り合う状態は、1 つの状態として数える (ADR-0045)。
/// どの規則も性質も処理役の番号を読まないので、移り合う状態からは同じことが起き、同じ判定になる。
pub(crate) struct Visited {
    /// 状態の代表と、その番号。
    ids: BTreeMap<State, u32>,
    count: u32,
    limit: StateLimit,
    /// 上限のために、番号を付けなかった状態がある。
    refused: bool,
}

impl Visited {
    /// 上限に届いたあとは、新しい状態に `None` を返す。
    pub(crate) fn visit(&mut self, state: &State) -> Option<u32> {
        match self.ids.entry(state.canonical()) {
            Entry::Occupied(entry) => Some(*entry.get()),
            Entry::Vacant(_) if self.count == self.limit.0 => {
                self.refused = true;
                None
            }
            Entry::Vacant(entry) => {
                let id = *entry.insert(self.count);
                self.count += 1;
                Some(id)
            }
        }
    }
}

/// 初期状態から 1 つの状態までの手順。
///
/// 等しい状態でも attempt の番号は違いうる。まとめて数える状態は、処理役の番号も違いうる。
/// そのため、`state` は `path` のとおりに進めた状態そのものにする。代表には置き換えない。
pub(crate) struct Node {
    pub(crate) id: u32,
    pub(crate) state: Rc<State>,
    path: Option<Rc<Step>>,
}

struct Step {
    action: Action,
    before: Option<Rc<Step>>,
}

impl Node {
    pub(crate) fn trace(&self) -> Vec<Action> {
        let mut trace: Vec<_> = iter::successors(self.path.as_ref(), |step| step.before.as_ref())
            .map(|step| step.action)
            .collect();
        trace.reverse();
        trace
    }
}

/// 幅優先探索。初期状態から近い順に状態を返す。
pub(crate) struct Search<'a> {
    system: &'a System<'a>,
    pub(crate) visited: Visited,
    /// この探索が待ち行列に入れた状態。`visited` には、ほかの経路で訪れた状態も入る。
    queued: BTreeSet<u32>,
    queue: VecDeque<Node>,
}

impl<'a> Search<'a> {
    pub(crate) fn new(system: &'a System<'a>, limit: StateLimit) -> Search<'a> {
        let mut search = Search {
            system,
            visited: Visited {
                ids: BTreeMap::new(),
                count: 0,
                limit,
                refused: false,
            },
            queued: BTreeSet::new(),
            queue: VecDeque::new(),
        };
        let initial = State::initial(system.stage, system.bounds);
        search.reach(Rc::new(initial), None);
        search
    }

    pub(crate) fn pop(&mut self) -> Option<Node> {
        self.queue.pop_front()
    }

    /// `node` の次の状態を待ち行列に足す。上限に届いたら、そのあとは何も足さない。
    ///
    /// 足し続けると、飛ばした状態より遠い状態が並び、最初の違反が最短と言えなくなる。
    pub(crate) fn expand(&mut self, node: &Node) {
        for action in self.system.enabled(&node.state) {
            if self.visited.refused {
                return;
            }
            let before = node.path.clone();
            let path = Some(Rc::new(Step { action, before }));
            self.reach(self.system.after(&node.state, action), path);
        }
    }

    fn reach(&mut self, state: Rc<State>, path: Option<Rc<Step>>) {
        if let Some(id) = self.visited.visit(&state)
            && self.queued.insert(id)
        {
            self.queue.push_back(Node { id, state, path });
        }
    }

    /// 違反を見つけないまま探索を終えたときの結果。
    pub(crate) fn unviolated(&self) -> CheckOutcome {
        let bounds = self.system.bounds;
        let states = self.visited.count;
        if self.visited.refused {
            CheckOutcome::LimitReached { bounds, states }
        } else {
            CheckOutcome::Holds { bounds, states }
        }
    }
}
