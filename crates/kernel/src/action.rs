/// 仕事の単位の番号。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ItemId(pub u32);

/// Item を 1 回届けることの番号。`Dispatch` の順に 0 から振り、使い回さない。
///
/// 合計は `u32` に収まる (ADR-0023)。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AttemptId(pub u32);

/// 処理役の番号。0 から `replicas` の 1 つ手前まで。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProcId(pub u32);

/// 状態を変える 1 手。
///
/// ```
/// use slo_kernel::{Action, AttemptId, ProcId};
/// Action::Start(AttemptId(0), ProcId(1));
/// ```
///
/// 番号を取り違えるとコンパイルできない。
///
/// ```compile_fail,E0308
/// use slo_kernel::{Action, AttemptId, ProcId};
/// Action::Start(ProcId(1), AttemptId(0));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// 初回の送信、または再送。
    Dispatch(ItemId),
    /// 届けた側があきらめる。
    GiveUp(ItemId),
    /// 処理役が attempt を引き受ける。
    Start(AttemptId, ProcId),
    /// Store に効果を残す。
    Effect(AttemptId),
    Ack(AttemptId),
    /// 処理役が止まり、持っていた attempt がすべて消える。
    Crash(ProcId),
    /// 複製が、応答中の node に追いつく。
    Replicate(ItemId),
    /// 応答中の node が失われる。
    StoreFail,
    /// 残った node が応答を始める。
    StoreRecover,
}

impl Action {
    pub fn is_fault(self) -> bool {
        matches!(self, Action::Crash(_) | Action::StoreFail)
    }
}
