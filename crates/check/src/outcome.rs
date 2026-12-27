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
    /// ブラウザの中で検査を終わらせる上限。ここで打ち切ると、Wasm で約 70 MB を使う。
    /// 時間は処理役の数で延びる。100 台で約 0.6 秒、1 万台で約 10 秒かかる。
    pub const BROWSER: StateLimit = StateLimit(100_000);
}
