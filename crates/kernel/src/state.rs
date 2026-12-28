use std::cmp::Ordering;
use std::collections::{BTreeSet, VecDeque};

use slo_model::{FaultBounds, Stage};

use crate::action::{AttemptId, ItemId, ProcId};
use crate::per_item::PerItem;
use crate::store::StoreState;

/// プロトコルの状態。`apply` だけが変える。
///
/// attempt の番号だけが違う 2 つの状態は等しい。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct State {
    /// 届け始めた Item。まだ届けていない Item は、既定の値のままである。
    pub(crate) items: PerItem<Item>,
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
            items: PerItem::default(),
            store: StoreState::initial(stage.store().nodes()),
            crashed: BTreeSet::new(),
            crashes_left: faults.processor_crashes().get(),
            store_failures_left: faults.store_failures().get(),
            live: Live::default(),
        }
    }

    /// これまでに届けた回数。
    pub fn attempts(&self, item: ItemId) -> u32 {
        self.items.get(item).attempts
    }

    pub fn outcome(&self, item: ItemId) -> Option<Outcome> {
        self.items.get(item).outcome
    }

    /// 応答中の node の effect 数。
    pub fn effects(&self, item: ItemId) -> u32 {
        self.store.effects().map_or(0, |effects| effects.get(item))
    }

    /// 消えた attempt と、まだ届けていない番号には `None` を返す。
    pub fn attempt(&self, id: AttemptId) -> Option<Attempt> {
        self.live.get(id)
    }

    pub(crate) fn decide(&mut self, item: ItemId, outcome: Outcome) {
        self.items.update(item, |item| {
            item.outcome.get_or_insert(outcome);
        });
    }

    /// 処理役の番号を `to` で付け替えた状態。
    ///
    /// どの規則も、処理役の番号を、等しいかどうかでしか読まない。
    /// `to` が処理役の並べ替えなら、付け替えた状態からは、付け替えた手で、付け替えた状態へ進む。
    #[must_use]
    pub fn renamed(&self, to: impl Fn(ProcId) -> ProcId) -> State {
        State {
            crashed: self.crashed.iter().map(|&proc| to(proc)).collect(),
            live: self.live.renamed(&to),
            ..self.clone()
        }
    }

    /// 処理役の番号の付け替えで移り合う状態の、代表。移り合う 2 つの状態は、同じ代表を持つ。
    ///
    /// attempt を持つ処理役を、持っている attempt の並びの順に 0 から並べ、止まった処理役をその次に並べる。
    /// attempt を持たず、止まってもいない処理役は、状態に現れない。
    #[must_use]
    pub fn canonical(&self) -> State {
        let names = self.canonical_names();
        self.renamed(|proc| new_name(&names, proc))
    }

    /// 代表を、比べるだけの形にした鍵。2 つの状態の鍵が等しいのは、代表が等しいときで、そのときに限る。
    ///
    /// 検査器は、訪れた状態を鍵で覚える。状態どうしを比べると、比べるたびに attempt を並べ直す。鍵は、作るときに 1 度だけ並べる。
    #[must_use]
    pub fn key(&self) -> Key {
        let names = self.canonical_names();
        let mut live: Vec<Attempt> = self
            .live
            .iter()
            .map(|(_, attempt)| Attempt {
                phase: attempt.phase.renamed(|proc| new_name(&names, proc)),
                ..attempt
            })
            .collect();
        live.sort_unstable();
        Key {
            crashes_left: self.crashes_left,
            store_failures_left: self.store_failures_left,
            crashed: self.crashed.len(),
            live,
            items: self.items.clone(),
            store: self.store.clone(),
        }
    }

    /// 代表での番号の順に並べた、いまの番号。attempt を持つ処理役、止まった処理役の順。
    fn canonical_names(&self) -> Vec<ProcId> {
        // 処理役ごとの、持っている attempt。処理役、Item、進み具合の順に並べる。
        let mut held: Vec<Held> = self
            .live
            .iter()
            .filter_map(|(_, attempt)| {
                let (step, proc) = attempt.phase.held()?;
                Some(Held(proc, attempt.item, step))
            })
            .collect();
        held.sort_unstable();
        let mut busy: Vec<&[Held]> = held.chunk_by(|one, other| one.0 == other.0).collect();
        // 同じ並びを持つ 2 台は、入れ替えても同じ状態になる。どちらを先にしてもよい。
        busy.sort_unstable_by(|one, other| {
            one.iter()
                .map(Held::attempt)
                .cmp(other.iter().map(Held::attempt))
        });
        busy.iter()
            .filter_map(|held| held.first().map(|held| held.0))
            .chain(self.crashed.iter().copied())
            .collect()
    }

    /// attempt を持つ処理役。番号の小さい順。
    pub(crate) fn busy(&self) -> BTreeSet<ProcId> {
        self.live
            .iter()
            .filter_map(|(_, attempt)| attempt.phase.held())
            .map(|(_, proc)| proc)
            .collect()
    }
}

/// 代表での番号。`names` にない処理役は、状態に現れないので、そのまま返す。
fn new_name(names: &[ProcId], proc: ProcId) -> ProcId {
    (0..)
        .map(ProcId)
        .zip(names)
        .find(|&(_, &old)| old == proc)
        .map_or(proc, |(new, _)| new)
}

/// 状態の代表を、比べるだけの形にしたもの。`State::key` が作る。
///
/// 代表では、止まった処理役の番号は、attempt を持つ処理役の次から続く。台数だけを持てば足りる。
/// 生きている attempt は、並べてある。attempt の番号は持たない。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    crashes_left: u32,
    store_failures_left: u32,
    crashed: usize,
    live: Vec<Attempt>,
    items: PerItem<Item>,
    store: StoreState,
}

/// 処理役が持つ attempt の 1 つ。処理役、Item、進み具合の順に並ぶ。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Held(ProcId, ItemId, Step);

impl Held {
    /// 処理役の番号を除いたもの。
    fn attempt(&self) -> (ItemId, Step) {
        (self.1, self.2)
    }
}

/// 処理役が attempt をどこまで進めたか。`Phase` から処理役の番号を除いたもの。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    Started,
    Effected,
    Acked,
}

impl Phase {
    /// attempt を持つ処理役と、どこまで進めたか。処理役を待っている attempt は `None`。
    fn held(self) -> Option<(Step, ProcId)> {
        match self {
            Phase::Waiting => None,
            Phase::Started(proc) => Some((Step::Started, proc)),
            Phase::Effected(proc) => Some((Step::Effected, proc)),
            Phase::Acked(proc) => Some((Step::Acked, proc)),
        }
    }

    fn renamed(self, to: impl Fn(ProcId) -> ProcId) -> Phase {
        match self {
            Phase::Waiting => Phase::Waiting,
            Phase::Started(proc) => Phase::Started(to(proc)),
            Phase::Effected(proc) => Phase::Effected(to(proc)),
            Phase::Acked(proc) => Phase::Acked(to(proc)),
        }
    }
}

/// 生きている attempt の集まり。
///
/// 番号は、駆動する側が timer などから attempt を指すためにある。
/// どの規則も番号の大小を読まないので、番号だけが違う状態からは同じことが起きる。比較は番号を見ない。
///
/// 番号は、届けた順に振る。古い attempt から消えていくので、いちばん古い生きた attempt から先だけを並びに持つ。
/// 番号で直接引ける。
#[derive(Clone, Debug, Default)]
pub(crate) struct Live {
    /// 番号が `first` から続く attempt。次に届ける attempt の番号は、`first` に長さを足した数である。
    /// 消えた attempt は `None`。先頭は `None` にしない。
    attempts: VecDeque<Option<Attempt>>,
    first: u32,
}

impl Live {
    pub(crate) fn iter(&self) -> impl Iterator<Item = (AttemptId, Attempt)> {
        (self.first..)
            .zip(&self.attempts)
            .filter_map(|(id, attempt)| attempt.map(|attempt| (AttemptId(id), attempt)))
    }

    pub(crate) fn get(&self, id: AttemptId) -> Option<Attempt> {
        self.attempts.get(self.index(id)?).copied().flatten()
    }

    pub(crate) fn add(&mut self, item: ItemId) {
        let phase = Phase::Waiting;
        self.attempts.push_back(Some(Attempt { item, phase }));
    }

    pub(crate) fn start(&mut self, id: AttemptId, proc: ProcId) {
        if let Some(attempt) = self.slot(id).and_then(Option::as_mut) {
            attempt.phase = Phase::Started(proc);
        }
    }

    /// effect と ack の片方を終える。もう片方も済んでいれば、attempt は消える。
    pub(crate) fn finish(&mut self, id: AttemptId, half: fn(ProcId) -> Phase) -> Option<ItemId> {
        let slot = self.slot(id)?;
        let attempt = slot.as_mut()?;
        let item = attempt.item;
        if let Phase::Started(proc) = attempt.phase {
            attempt.phase = half(proc);
        } else {
            *slot = None;
            self.drop_dead_front();
        }
        Some(item)
    }

    pub(crate) fn crash(&mut self, crashed: ProcId) {
        for slot in &mut self.attempts {
            let on_crashed = slot
                .and_then(|attempt| attempt.phase.held())
                .is_some_and(|(_, proc)| proc == crashed);
            if on_crashed {
                *slot = None;
            }
        }
        self.drop_dead_front();
    }

    /// 処理役の番号だけを付け替える。attempt の番号は変えない。
    fn renamed(&self, to: &impl Fn(ProcId) -> ProcId) -> Live {
        Live {
            attempts: self
                .attempts
                .iter()
                .map(|slot| {
                    slot.map(|attempt| Attempt {
                        phase: attempt.phase.renamed(to),
                        ..attempt
                    })
                })
                .collect(),
            first: self.first,
        }
    }

    /// 並びの中の位置。まだ振っていない番号と、先頭より古い番号には `None` を返す。
    fn index(&self, id: AttemptId) -> Option<usize> {
        usize::try_from(id.0.checked_sub(self.first)?).ok()
    }

    fn slot(&mut self, id: AttemptId) -> Option<&mut Option<Attempt>> {
        let index = self.index(id)?;
        self.attempts.get_mut(index)
    }

    /// 先頭に並んだ、消えた attempt を捨てる。
    fn drop_dead_front(&mut self) {
        while let Some(None) = self.attempts.front() {
            self.attempts.pop_front();
            self.first += 1;
        }
    }

    fn sorted(&self) -> Vec<Attempt> {
        let mut attempts: Vec<_> = self.attempts.iter().flatten().copied().collect();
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

/// 生きている attempt の持ち方は、速さのためにある。答えには現れないので、形を直接確かめる。
#[cfg(test)]
mod live_finish {
    mod いちばん古い生きた_attempt_から先だけを持つ {
        use crate::action::{AttemptId, ItemId, ProcId};
        use crate::state::{Live, Phase};

        /// 3 つ届けて、どれも処理役 0 に渡す。
        fn three_started() -> Live {
            let mut live = Live::default();
            for id in 0..3 {
                live.add(ItemId(0));
                live.start(AttemptId(id), ProcId(0));
            }
            live
        }

        fn finish(live: &mut Live, id: u32) {
            live.finish(AttemptId(id), Phase::Effected);
            live.finish(AttemptId(id), Phase::Acked);
        }

        fn alive(live: &Live) -> Vec<u32> {
            live.iter().map(|(id, _)| id.0).collect()
        }

        #[test]
        fn 状態遷移_古い順に2つ終える_なら_並びは1つに縮み残った番号で引ける() {
            let mut live = three_started();
            finish(&mut live, 0);
            finish(&mut live, 1);
            assert_eq!((live.attempts.len(), live.first), (1, 2));
            assert_eq!(alive(&live), [2]);
            assert!(live.get(AttemptId(2)).is_some());
            assert_eq!(live.get(AttemptId(0)), None);
            assert_eq!(live.get(AttemptId(3)), None);
        }

        /// 真ん中だけが消えたら、空きとして残る。先頭が消えたときに、まとめて捨てる。
        #[test]
        fn 状態遷移_真ん中を終えてから先頭を終える_なら_空きが残りそのあと2つ縮む() {
            let mut live = three_started();
            finish(&mut live, 1);
            assert_eq!((live.attempts.len(), live.first), (3, 0));
            assert_eq!(alive(&live), [0, 2]);
            finish(&mut live, 0);
            assert_eq!((live.attempts.len(), live.first), (1, 2));
            assert_eq!(alive(&live), [2]);
        }

        #[test]
        fn 状態遷移_終えたあとで届ける_なら_続きの番号が付く() {
            let mut live = three_started();
            finish(&mut live, 0);
            live.add(ItemId(1));
            assert_eq!(alive(&live), [1, 2, 3]);
            assert_eq!(
                live.get(AttemptId(3)).map(|attempt| attempt.item),
                Some(ItemId(1))
            );
        }

        /// 処理役 0 が持つ 2 つが消え、処理役 1 が持つ 1 つと、待っている 1 つが残る。
        #[test]
        fn 状態遷移_先頭の2つを持つ処理役が止まる_なら_その2つが消えて並びが縮む() {
            let mut live = Live::default();
            for (id, proc) in [(0, 0), (1, 0), (2, 1)] {
                live.add(ItemId(0));
                live.start(AttemptId(id), ProcId(proc));
            }
            live.add(ItemId(0));
            live.crash(ProcId(0));
            assert_eq!((live.attempts.len(), live.first), (2, 2));
            assert_eq!(alive(&live), [2, 3]);
        }
    }
}
