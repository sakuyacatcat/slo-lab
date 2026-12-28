use slo_kernel::Action;
use slo_model::FaultBounds;

/// 1 つの性質を調べた結果。
#[derive(Clone, Debug, PartialEq)]
pub enum CheckOutcome {
    /// 到達できる状態をすべて調べた。違反はない。
    Holds { bounds: FaultBounds, states: u32 },
    /// `trace` は、初期状態から違反の状態までの最短の手順。
    Violated {
        bounds: FaultBounds,
        trace: Vec<Action>,
    },
    /// 状態の数の上限まで調べた。違反は見つかっていない。
    LimitReached { bounds: FaultBounds, states: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct CheckOutcomes {
    pub no_duplicate_effect: CheckOutcome,
    pub no_lost_acked_work: CheckOutcome,
    pub always_completable: CheckOutcome,
}

/// 1 回の探索で訪れる状態の数の上限。どの `u32` も正しい。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateLimit(pub u32);

impl StateLimit {
    /// ブラウザの中で調べる上限。ここで打ち切ると、Wasm で約 70 MB を使う (ADR-0038)。
    ///
    /// 台数によらない。検査器は、処理役の番号の付け替えで移り合う状態と手を、1 つにまとめる (ADR-0045)。
    /// 状態 1 つを調べる仕事は、生きている attempt の数で決まり、処理役の台数では増えない。
    pub fn browser() -> StateLimit {
        StateLimit(100_000)
    }
}
