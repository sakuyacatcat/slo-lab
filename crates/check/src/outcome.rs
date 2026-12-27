use slo_kernel::Action;
use slo_model::{Count, FaultBounds};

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
    /// 処理役が `FEW_PROCESSORS` 台までの構成を、ブラウザの中で調べる上限。ここで打ち切ると、Wasm で約 70 MB を使う。
    const BROWSER_STATES: u32 = 100_000;

    /// この台数までは、状態の数だけで仕事量が決まるとみなす。
    const FEW_PROCESSORS: u32 = 20;

    /// 処理役が `replicas` 台の構成を、ブラウザの中で調べる上限 (ADR-0038)。
    ///
    /// 検査器は、状態を 1 つ調べるたびに処理役を全部並べる。仕事量は、状態の数と処理役の数の積で増える。
    /// 積を 200 万までにする。20 台までは 100,000 状態で、それより多いと、台数に反比例して減る。
    pub fn browser(replicas: Count) -> StateLimit {
        let work = Self::BROWSER_STATES * Self::FEW_PROCESSORS;
        StateLimit(work / replicas.get().max(Self::FEW_PROCESSORS))
    }
}
