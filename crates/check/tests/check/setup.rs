use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed};
use slo_kernel::State;
use slo_model::unvalidated as raw;
use slo_model::{FaultBounds, Stage, validate};

/// checker の結果を変える設定だけを並べた構成。
#[derive(Clone, Copy, Debug)]
pub struct Setup {
    pub max_attempts: u32,
    pub replicas: u32,
    pub crashes: u32,
    pub store_failures: u32,
    pub nodes: Nodes,
    pub idempotent: bool,
    pub ack: Ack,
}

#[derive(Clone, Copy, Debug)]
pub enum Nodes {
    Single,
    Sync,
    Async,
}

#[derive(Clone, Copy, Debug)]
pub enum Ack {
    AfterEffect,
    BeforeEffect,
}

/// 既定の Web の構成。
pub const WEB: Setup = Setup {
    max_attempts: 2,
    replicas: 3,
    crashes: 1,
    store_failures: 0,
    nodes: Nodes::Sync,
    idempotent: true,
    ack: Ack::AfterEffect,
};

/// 判定表の前提。処理役 2 台、crash 1 回まで。
pub const BASE: Setup = Setup { replicas: 2, ..WEB };

impl Setup {
    pub fn validated(self) -> (Stage, FaultBounds) {
        let standby = |replication| raw::StoreNodes::Standby {
            replication,
            failover: 30.0,
        };
        let spec = validate(&raw::Spec {
            peak_share: None,
            faults_per_year: None,
            stage: raw::Stage {
                delivery: raw::Delivery {
                    max_attempts: self.max_attempts.into(),
                    redelivery: raw::Redelivery::ClientRetry { timeout: 1.0 },
                    ack: match self.ack {
                        Ack::AfterEffect => raw::AckOrder::AfterEffect { effect_at: 0.8 },
                        Ack::BeforeEffect => raw::AckOrder::BeforeEffect,
                    },
                },
                pool: raw::Pool {
                    replicas: self.replicas.into(),
                    concurrency: 3.0,
                    service: raw::ServiceTime::Exponential { mean: 0.02 },
                },
                store: raw::Store {
                    nodes: match self.nodes {
                        Nodes::Single => raw::StoreNodes::Single,
                        Nodes::Sync => standby(raw::Replication::Sync),
                        Nodes::Async => standby(raw::Replication::Async { lag: 0.5 }),
                    },
                    idempotent_effect: self.idempotent,
                },
            },
            workload: raw::Workload::Open {
                normal: 200.0,
                peak: 450.0,
            },
            slos: Vec::new(),
            faults: raw::FaultBounds {
                processor_crashes: self.crashes.into(),
                store_failures: self.store_failures.into(),
            },
            scenarios: Vec::new(),
        })
        .expect("規則を満たす構成");
        (spec.stage(), spec.faults())
    }

    pub fn initial(self) -> (Stage, State) {
        let (stage, faults) = self.validated();
        (stage, State::initial(&stage, faults))
    }
}

/// Store の node と ack の順を決めたときの 72 構成。6 組を合わせて 432 構成になる。
pub fn grid(nodes: Nodes, ack: Ack) -> Vec<Setup> {
    let mut setups = Vec::new();
    for max_attempts in 1..=2 {
        for replicas in 1..=2 {
            for crashes in 0..=2 {
                for store_failures in 0..=2 {
                    for idempotent in [false, true] {
                        setups.push(Setup {
                            max_attempts,
                            replicas,
                            crashes,
                            store_failures,
                            nodes,
                            idempotent,
                            ack,
                        });
                    }
                }
            }
        }
    }
    setups
}

/// 環境変数 `PROPTEST_RNG_SEED` と `PROPTEST_CASES` は、この設定より優先される。
pub fn config() -> Config {
    Config {
        rng_seed: RngSeed::Fixed(20_261_225),
        failure_persistence: None,
        ..Config::default()
    }
}

/// `grid` と同じ範囲から選ぶ。
pub fn setups() -> impl Strategy<Value = Setup> {
    (
        1..=2_u32,
        1..=2_u32,
        0..=2_u32,
        0..=2_u32,
        prop_oneof![Just(Nodes::Single), Just(Nodes::Sync), Just(Nodes::Async)],
        any::<bool>(),
        prop_oneof![Just(Ack::AfterEffect), Just(Ack::BeforeEffect)],
    )
        .prop_map(
            |(max_attempts, replicas, crashes, store_failures, nodes, idempotent, ack)| Setup {
                max_attempts,
                replicas,
                crashes,
                store_failures,
                nodes,
                idempotent,
                ack,
            },
        )
}
