use slo_model::unvalidated as raw;
use slo_model::{
    Attempts, Count, Fault, Load, Rate, Ratio, Replication, Seconds, Spec, SpecError, StoreNodes,
    validate,
};

/// App が DB に書き込むのは、処理時間のうちこの割合が過ぎたとき。
const DB_WRITE_AT: f64 = 0.8;

/// 障害を起こす時刻。先に、障害のない状態を 60 秒走らせる。
const FAULT_AT: f64 = 60.0;

/// LB の後ろに App が並び、DB に書き込む構成。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WebInput {
    pub normal_traffic: Rate,
    pub peak_traffic: Rate,
    pub app_replicas: Count,
    /// App 1 台が同時に処理する request の数。
    pub app_concurrency: Count,
    pub mean_processing_time: Seconds,
    pub client_timeout: Seconds,
    /// 初回を含む送信回数の上限。1 は retry なし。
    pub max_attempts: Attempts,
    pub db: StoreNodes,
    pub idempotent_write: bool,
    pub availability_objective: Ratio,
    pub availability_window: Seconds,
    pub latency_threshold: Seconds,
    pub latency_objective: Ratio,
}

pub fn web(input: WebInput) -> Result<Spec, Vec<SpecError>> {
    validate(&raw::Spec {
        stage: raw::Stage {
            delivery: raw::Delivery {
                max_attempts: input.max_attempts.get().into(),
                redelivery: raw::Redelivery::ClientRetry {
                    timeout: input.client_timeout.get(),
                },
                ack: raw::AckOrder::AfterEffect {
                    effect_at: DB_WRITE_AT,
                },
            },
            pool: raw::Pool {
                replicas: input.app_replicas.get().into(),
                concurrency: input.app_concurrency.get().into(),
                service: raw::ServiceTime::Exponential {
                    mean: input.mean_processing_time.get(),
                },
            },
            store: raw::Store {
                nodes: raw_nodes(input.db),
                idempotent_effect: input.idempotent_write,
            },
        },
        workload: raw::Workload::Open {
            normal: input.normal_traffic.get(),
            peak: input.peak_traffic.get(),
        },
        slos: vec![
            raw::Slo::Availability {
                objective: input.availability_objective.get(),
                window: input.availability_window.get(),
            },
            raw::Slo::Latency {
                threshold: input.latency_threshold.get(),
                objective: input.latency_objective.get(),
            },
        ],
        faults: raw::FaultBounds {
            processor_crashes: 1.0,
            store_failures: 1.0,
        },
        scenarios: [Load::Normal, Load::Peak]
            .into_iter()
            .flat_map(scenarios)
            .collect(),
    })
}

fn scenarios(load: Load) -> [raw::Scenario; 3] {
    let failing = |fault| raw::Scenario {
        load,
        faults: vec![raw::TimedFault {
            fault,
            at: raw::FaultTime::At(FAULT_AT),
        }],
    };
    [
        raw::Scenario {
            load,
            faults: Vec::new(),
        },
        failing(Fault::ProcessorCrash),
        failing(Fault::StoreFailure),
    ]
}

fn raw_nodes(nodes: StoreNodes) -> raw::StoreNodes {
    match nodes {
        StoreNodes::Single => raw::StoreNodes::Single,
        StoreNodes::Standby {
            replication,
            failover,
        } => raw::StoreNodes::Standby {
            replication: match replication {
                Replication::Sync => raw::Replication::Sync,
                Replication::Async { lag } => raw::Replication::Async { lag: lag.get() },
            },
            failover: failover.get(),
        },
    }
}
