use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Spec;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct SimulateRequest {
    pub spec: Spec,
    pub seed: u32,
}

/// 場面 1 つを走らせた結果。時刻と長さは秒。
///
/// 障害の時刻が `sweep` の場面では、どの数も、試した時刻の中で最悪の値。別々の時刻の値でありうる。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Simulated {
    Open {
        /// 到着を受け付けた長さ。
        observed_seconds: u32,
        counts: Counts,
        /// 障害のない場面では `null`。
        incident: Option<Incident>,
    },
    Backlog {
        counts: Counts,
        completion: Completion,
        /// `Sweep` の障害ごとに 1 つ、場面に書いた順。完了がいちばん遅くなった組の、障害の時刻。
        worst_fault_times: Vec<f64>,
        /// `Sweep` の時刻の組ごとの完了。試した順。`Sweep` がなければ空。
        swept: Vec<Completion>,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct Counts {
    pub arrivals: u32,
    pub succeeded: u32,
    pub gave_up: u32,
    /// 実行の終わりまでに結末が決まらなかった Item。
    pub pending: u32,
    /// 応答中の node に残った、2 回目以降の effect。
    pub duplicates: u32,
    /// 成功したのに effect が失われた Item。
    pub lost: u32,
    /// `latency` の SLO ごとに 1 つ。`Spec` に書いた順。
    pub within: Vec<Within>,
    /// 生きている attempt に timeout が起きた回数。
    pub live_timeouts: u32,
}

/// 到着から `threshold` 以内に成功した Item。割合の分母は `arrivals`。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct Within {
    pub threshold: f64,
    pub succeeded: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct Incident {
    /// 障害がなくても失敗した Item。
    pub baseline_failures: u32,
    pub recovery: Recovery,
}

/// 障害がなくても失敗が続く負荷では、同じだけ失敗し続けていても `recovered` になる。`baseline_failures` と合わせて読む。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Recovery {
    Recovered {
        /// 最後の障害から回復までの長さ。
        after: f64,
        /// それまでに、障害なしより多く失敗した Item。
        extra_failures: u32,
    },
    /// 上限まで走らせても、回復を確かめられなかった。
    DoesNotRecover,
    /// 障害のあと、秒数の上限より前に、到着の件数の上限に届いた。回復するかどうかは分からない。
    CutShort,
    /// 最後の障害の時刻より前に上限に届いた。
    FaultNotReached,
}

/// 全 Item が成功して終わる時刻。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Completion {
    At {
        /// `backlog` の `start` と同じ原点から数える。
        time: f64,
    },
    /// 全 Item が成功したが、365 日を過ぎていた。
    AfterMaxSeconds,
    /// 成功しない Item が残った。
    Never,
}
