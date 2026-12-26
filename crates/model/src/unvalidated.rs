//! 検証前の `Spec`。同じ木の形を、素の数値で持つ。`validate` の入力にだけ使う。

use crate::spec::{Fault, Load};

#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub stage: Stage,
    pub workload: Workload,
    pub slos: Vec<Slo>,
    pub faults: FaultBounds,
    pub scenarios: Vec<Scenario>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub delivery: Delivery,
    pub pool: Pool,
    pub store: Store,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Delivery {
    pub max_attempts: u32,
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
    pub replicas: u32,
    pub concurrency: u32,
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
    Backlog { items: u32, start: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slo {
    Availability { objective: f64, window: f64 },
    Latency { threshold: f64, objective: f64 },
    Completion { deadline: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaultBounds {
    pub processor_crashes: u32,
    pub store_failures: u32,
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
    Sweep { points: u32 },
}
