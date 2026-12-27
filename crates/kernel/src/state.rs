use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use slo_model::{FaultBounds, Stage};

use crate::action::{AttemptId, ItemId, ProcId};
use crate::store::StoreState;

/// プロトコルの状態。`apply` だけが変える。
///
/// attempt の番号だけが違う 2 つの状態は等しい。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct State {
    pub(crate) items: BTreeMap<ItemId, Item>,
    pub(crate) store: StoreState,
    pub(crate) crashed: BTreeSet<ProcId>,
    pub(crate) crashes_left: u32,
    pub(crate) store_failures_left: u32,
    pub(crate) live: Live,
}

/// 届け始めた Item。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Item {
    pub(crate) attempts: u32,
    pub(crate) outcome: Option<Outcome>,
}

/// Item の結末。先に起きたほうで決まり、あとから変わらない。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    Succeeded,
    GaveUp,
}

/// 生きている attempt。effect と ack の両方を終えるか、処理役が止まると消える。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Attempt {
    pub item: ItemId,
    pub phase: Phase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    /// 処理役を待っている。
    Waiting,
    Started(ProcId),
    /// effect を残した。ack はまだ。
    Effected(ProcId),
    /// ack を返した。effect はまだ。
    Acked(ProcId),
}

impl State {
    pub fn initial(stage: &Stage, faults: FaultBounds) -> State {
        State {
            items: BTreeMap::new(),
            store: StoreState::initial(stage.store().nodes()),
            crashed: BTreeSet::new(),
            crashes_left: faults.processor_crashes().get(),
            store_failures_left: faults.store_failures().get(),
            live: Live::default(),
        }
    }

    /// これまでに届けた回数。
    pub fn attempts(&self, item: ItemId) -> u32 {
        self.items.get(&item).map_or(0, |item| item.attempts)
    }

    pub fn outcome(&self, item: ItemId) -> Option<Outcome> {
        self.items.get(&item).and_then(|item| item.outcome)
    }

    /// 応答中の node の effect 数。
    pub fn effects(&self, item: ItemId) -> u32 {
        self.store
            .effects()
            .and_then(|effects| effects.get(&item))
            .copied()
            .unwrap_or(0)
    }

    /// 消えた attempt と、まだ届けていない番号には `None` を返す。
    pub fn attempt(&self, id: AttemptId) -> Option<Attempt> {
        self.live.attempts.get(&id).copied()
    }

    pub(crate) fn decide(&mut self, item: ItemId, outcome: Outcome) {
        self.items
            .entry(item)
            .or_default()
            .outcome
            .get_or_insert(outcome);
    }
}

/// 生きている attempt の集まり。
///
/// 番号は、駆動する側が timer などから attempt を指すためにある。
/// どの規則も番号の大小を読まないので、番号だけが違う状態からは同じことが起きる。比較は番号を見ない。
#[derive(Clone, Debug, Default)]
pub(crate) struct Live {
    attempts: BTreeMap<AttemptId, Attempt>,
    next: u32,
}

impl Live {
    pub(crate) fn iter(&self) -> impl Iterator<Item = (AttemptId, Attempt)> {
        self.attempts.iter().map(|(&id, &attempt)| (id, attempt))
    }

    pub(crate) fn add(&mut self, item: ItemId) {
        let phase = Phase::Waiting;
        self.attempts
            .insert(AttemptId(self.next), Attempt { item, phase });
        self.next += 1;
    }

    pub(crate) fn start(&mut self, id: AttemptId, proc: ProcId) {
        if let Some(attempt) = self.attempts.get_mut(&id) {
            attempt.phase = Phase::Started(proc);
        }
    }

    /// effect と ack の片方を終える。もう片方も済んでいれば、attempt は消える。
    pub(crate) fn finish(&mut self, id: AttemptId, half: fn(ProcId) -> Phase) -> Option<ItemId> {
        let attempt = self.attempts.get_mut(&id)?;
        let item = attempt.item;
        if let Phase::Started(proc) = attempt.phase {
            attempt.phase = half(proc);
        } else {
            self.attempts.remove(&id);
        }
        Some(item)
    }

    pub(crate) fn crash(&mut self, crashed: ProcId) {
        self.attempts.retain(|_, attempt| match attempt.phase {
            Phase::Waiting => true,
            Phase::Started(proc) | Phase::Effected(proc) | Phase::Acked(proc) => proc != crashed,
        });
    }

    fn sorted(&self) -> Vec<Attempt> {
        let mut attempts: Vec<_> = self.attempts.values().copied().collect();
        attempts.sort_unstable();
        attempts
    }
}

impl Ord for Live {
    fn cmp(&self, other: &Live) -> Ordering {
        self.sorted().cmp(&other.sorted())
    }
}

impl PartialOrd for Live {
    fn partial_cmp(&self, other: &Live) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Live {
    fn eq(&self, other: &Live) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Live {}

/// `State` の derive は `Live` の `cmp` だけを呼ぶので、`partial_cmp` は crate の外から確かめられない。
#[cfg(test)]
mod live_partial_cmp {
    mod cmp_と同じ順を返す {
        use std::cmp::Ordering;

        use crate::action::{AttemptId, ItemId, ProcId};
        use crate::state::Live;

        fn started(id: AttemptId) -> Live {
            let mut live = Live::default();
            live.add(ItemId(0));
            live.add(ItemId(0));
            live.start(id, ProcId(0));
            live
        }

        #[test]
        fn 同値分割_処理役に渡したattemptの番号だけが違う_なら_equal() {
            let (first, second) = (started(AttemptId(0)), started(AttemptId(1)));
            assert_eq!(first.partial_cmp(&second), Some(Ordering::Equal));
        }
    }
}
