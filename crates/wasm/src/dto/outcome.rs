use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::FaultBounds;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct CheckOutcomes {
    pub no_duplicate_effect: CheckOutcome,
    pub no_lost_acked_work: CheckOutcome,
    pub always_completable: CheckOutcome,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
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

/// 状態を変える 1 手。`item`、`attempt`、`processor` は、それぞれ 0 から振った番号。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    Dispatch { item: u32 },
    GiveUp { item: u32 },
    Start { attempt: u32, processor: u32 },
    Effect { attempt: u32 },
    Ack { attempt: u32 },
    Crash { processor: u32 },
    Replicate { item: u32 },
    StoreFail,
    StoreRecover,
}
