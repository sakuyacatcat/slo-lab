//! field の名前は、誤りの場所が使う名前と同じにする。変えると、画面が場所から項目を引けない。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 個数の項目に書かれた数。`f64` だけで持つと、`3` を `3.0` と書き出す。
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Number {
    Integer(u32),
    Float(f64),
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct Spec {
    pub stage: Stage,
    pub workload: Workload,
    pub slos: Vec<Slo>,
    pub faults: FaultBounds,
    pub scenarios: Vec<Scenario>,
    /// 障害が 1 年に起きる見込みの回数。この項目のない入力は、見積もらない構成として読む。
    /// 見積もらない構成では、この項目を書き出さない。項目を足す前に渡された URL と、同じ JSON になる。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub faults_per_year: Option<FaultsPerYear>,
    /// 時間のうち、ピークの負荷が占める割合。0 以上 1 以下。書けば、Availability の見積もりで、通常とピークを 1 つに混ぜる。
    /// 書かないときは、JSON にも出さない。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub peak_share: Option<f64>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct Stage {
    pub delivery: Delivery,
    pub pool: Pool,
    pub store: Store,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct Delivery {
    #[ts(type = "number")]
    pub max_attempts: Number,
    pub redelivery: Redelivery,
    pub ack: AckOrder,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Redelivery {
    ClientRetry { timeout: f64 },
    Visibility { timeout: f64 },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AckOrder {
    AfterEffect { effect_at: f64 },
    BeforeEffect,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct Pool {
    #[ts(type = "number")]
    pub replicas: Number,
    #[ts(type = "number")]
    pub concurrency: Number,
    pub service: ServiceTime,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ServiceTime {
    Exponential { mean: f64 },
    Fixed { time: f64 },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct Store {
    pub nodes: StoreNodes,
    pub idempotent_effect: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum StoreNodes {
    Single,
    Standby {
        replication: Replication,
        failover: f64,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Replication {
    Sync,
    Async { lag: f64 },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Workload {
    Open {
        normal: f64,
        peak: f64,
    },
    Backlog {
        #[ts(type = "number")]
        items: Number,
        start: f64,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Slo {
    Availability {
        objective: f64,
        window: f64,
    },
    Latency {
        threshold: f64,
        objective: f64,
    },
    Completion {
        deadline: f64,
        /// 期限に間に合う実行の割合の目標。書かなければ、どの場面でも間に合うことを求める。書かないときは、JSON にも出さない。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        on_time: Option<f64>,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct FaultBounds {
    #[ts(type = "number")]
    pub processor_crashes: Number,
    #[ts(type = "number")]
    pub store_failures: Number,
}

/// 障害が 1 年に起きる見込みの回数。小数でもよい。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct FaultsPerYear {
    pub processor_crashes: f64,
    pub store_failures: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct Scenario {
    pub load: Load,
    pub faults: Vec<TimedFault>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Load {
    Normal,
    Peak,
    Backlog,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct TimedFault {
    pub fault: Fault,
    pub at: FaultTime,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Fault {
    ProcessorCrash,
    StoreFailure,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FaultTime {
    At {
        time: f64,
    },
    Sweep {
        #[ts(type = "number")]
        points: Number,
    },
}
