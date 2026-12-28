//! 検証前の `Spec`。同じ木の形を、素の `f64` で持つ。個数も、整数とは限らない。`validate` の入力にだけ使う。

use crate::spec::{Fault, Load};

#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub stage: Stage,
    pub workload: Workload,
    pub slos: Vec<Slo>,
    pub faults: FaultBounds,
    pub scenarios: Vec<Scenario>,
    /// 障害が 1 年に起きる見込みの回数。`None` は、見積もらない。
    pub faults_per_year: Option<FaultsPerYear>,
    /// 時間のうち、ピークの負荷が占める割合。`None` は、通常とピークを別々に見積もる。
    pub peak_share: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub delivery: Delivery,
    pub pool: Pool,
    pub store: Store,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Delivery {
    pub max_attempts: f64,
    pub redelivery: Redelivery,
    pub ack: AckOrder,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Redelivery {
    ClientRetry { timeout: f64 },
    Visibility { timeout: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AckOrder {
    AfterEffect { effect_at: f64 },
    BeforeEffect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pool {
    pub replicas: f64,
    pub concurrency: f64,
    pub service: ServiceTime,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ServiceTime {
    Exponential { mean: f64 },
    Fixed(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Store {
    pub nodes: StoreNodes,
    pub idempotent_effect: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StoreNodes {
    Single,
    Standby {
        replication: Replication,
        failover: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Replication {
    Sync,
    Async { lag: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Workload {
    Open { normal: f64, peak: f64 },
    Backlog { items: f64, start: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slo {
    Availability {
        objective: f64,
        window: f64,
    },
    Latency {
        threshold: f64,
        objective: f64,
    },
    /// `on_time` は、期限に間に合う実行の割合の目標。`None` は、どの場面でも間に合うことを求める。
    Completion {
        deadline: f64,
        on_time: Option<f64>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaultBounds {
    pub processor_crashes: f64,
    pub store_failures: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaultsPerYear {
    pub processor_crashes: f64,
    pub store_failures: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scenario {
    pub load: Load,
    pub faults: Vec<TimedFault>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimedFault {
    pub fault: Fault,
    pub at: FaultTime,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FaultTime {
    At(f64),
    Sweep { points: f64 },
}
