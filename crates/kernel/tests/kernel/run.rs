use slo_kernel::{Action, AttemptId, ItemId, ProcId, State, Timing, apply, guard};
use slo_model::unvalidated as raw;
use slo_model::{FaultBounds, Stage, validate};

/// kernel の動きを変える設定だけを並べた構成。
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nodes {
    Single,
    Sync,
    Async,
}

#[derive(Clone, Copy, Debug, PartialEq)]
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

pub const ITEM: ItemId = ItemId(0);
pub const DISPATCH: Action = Action::Dispatch(ITEM);
pub const GIVE_UP: Action = Action::GiveUp(ITEM);
pub const REPLICATE: Action = Action::Replicate(ITEM);

pub fn start(attempt: u32, proc: u32) -> Action {
    Action::Start(AttemptId(attempt), ProcId(proc))
}

pub fn effect(attempt: u32) -> Action {
    Action::Effect(AttemptId(attempt))
}

pub fn ack(attempt: u32) -> Action {
    Action::Ack(AttemptId(attempt))
}

pub fn crash(proc: u32) -> Action {
    Action::Crash(ProcId(proc))
}

/// 1 つの構成のもとで、手を 1 つずつ進める。
#[derive(Clone, Debug)]
pub struct Run {
    pub stage: Stage,
    pub state: State,
}

impl Run {
    pub fn new(setup: Setup) -> Run {
        let (stage, faults) = validated(setup);
        let state = State::initial(&stage, faults);
        Run { stage, state }
    }

    pub fn after(setup: Setup, steps: &[Action]) -> Run {
        let mut run = Run::new(setup);
        for &step in steps {
            run.step(step, Timing::Spurious);
        }
        run
    }

    pub fn allows(&self, action: Action, timing: Timing) -> bool {
        guard(&self.stage, &self.state, action, timing)
    }

    pub fn step(&mut self, action: Action, timing: Timing) {
        assert!(
            self.allows(action, timing),
            "{action:?} が通らない: {self:?}"
        );
        apply(&self.stage, &mut self.state, action);
    }
}

fn validated(setup: Setup) -> (Stage, FaultBounds) {
    let standby = |replication| raw::StoreNodes::Standby {
        replication,
        failover: 30.0,
    };
    let spec = validate(&raw::Spec {
        peak_share: None,
        faults_per_year: None,
        stage: raw::Stage {
            delivery: raw::Delivery {
                max_attempts: setup.max_attempts.into(),
                redelivery: raw::Redelivery::ClientRetry { timeout: 1.0 },
                ack: match setup.ack {
                    Ack::AfterEffect => raw::AckOrder::AfterEffect { effect_at: 0.8 },
                    Ack::BeforeEffect => raw::AckOrder::BeforeEffect,
                },
            },
            pool: raw::Pool {
                replicas: setup.replicas.into(),
                concurrency: 3.0,
                service: raw::ServiceTime::Exponential { mean: 0.02 },
            },
            store: raw::Store {
                nodes: match setup.nodes {
                    Nodes::Single => raw::StoreNodes::Single,
                    Nodes::Sync => standby(raw::Replication::Sync),
                    Nodes::Async => standby(raw::Replication::Async { lag: 0.5 }),
                },
                idempotent_effect: setup.idempotent,
            },
        },
        workload: raw::Workload::Open {
            normal: 200.0,
            peak: 450.0,
        },
        slos: Vec::new(),
        faults: raw::FaultBounds {
            processor_crashes: setup.crashes.into(),
            store_failures: setup.store_failures.into(),
        },
        scenarios: Vec::new(),
    })
    .expect("規則を満たす構成");
    (spec.stage(), spec.faults())
}
