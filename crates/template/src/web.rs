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
    spec(&Words {
        normal_traffic: input.normal_traffic.get(),
        peak_traffic: input.peak_traffic.get(),
        app_replicas: input.app_replicas.get().into(),
        app_concurrency: input.app_concurrency.get().into(),
        mean_processing_time: input.mean_processing_time.get(),
        client_timeout: input.client_timeout.get(),
        max_attempts: input.max_attempts.get().into(),
        db: raw_nodes(input.db),
        idempotent_write: input.idempotent_write,
        availability_objective: input.availability_objective.get(),
        availability_window: input.availability_window.get(),
        latency_threshold: input.latency_threshold.get(),
        latency_objective: input.latency_objective.get(),
    })
}

/// 画面を開いた直後に出す Web の構成 (ADR-0031)。
///
/// 通常 200 req/s、ピーク 300 req/s。App は 5 台で、処理能力は 750 req/s。retry は 1 回、DB は同期複製。
/// 30 日の 99.95% と、300 ms 以内が 99% を求める。
pub fn default_web() -> Result<Spec, Vec<SpecError>> {
    spec(&Words {
        normal_traffic: 200.0,
        peak_traffic: 300.0,
        app_replicas: 5.0,
        app_concurrency: 3.0,
        mean_processing_time: 0.02,
        client_timeout: 1.0,
        max_attempts: 2.0,
        db: raw::StoreNodes::Standby {
            replication: raw::Replication::Sync,
            failover: 30.0,
        },
        idempotent_write: true,
        availability_objective: 0.9995,
        availability_window: 2_592_000.0,
        latency_threshold: 0.3,
        latency_objective: 0.99,
    })
}

/// `WebInput` と同じ項目を、検証前の数で持つ。
struct Words {
    normal_traffic: f64,
    peak_traffic: f64,
    app_replicas: f64,
    app_concurrency: f64,
    mean_processing_time: f64,
    client_timeout: f64,
    max_attempts: f64,
    db: raw::StoreNodes,
    idempotent_write: bool,
    availability_objective: f64,
    availability_window: f64,
    latency_threshold: f64,
    latency_objective: f64,
}

fn spec(words: &Words) -> Result<Spec, Vec<SpecError>> {
    validate(&raw::Spec {
        peak_share: None,
        faults_per_year: None,
        stage: raw::Stage {
            delivery: raw::Delivery {
                max_attempts: words.max_attempts,
                redelivery: raw::Redelivery::ClientRetry {
                    timeout: words.client_timeout,
                },
                ack: raw::AckOrder::AfterEffect {
                    effect_at: DB_WRITE_AT,
                },
            },
            pool: raw::Pool {
                replicas: words.app_replicas,
                concurrency: words.app_concurrency,
                service: raw::ServiceTime::Exponential {
                    mean: words.mean_processing_time,
                },
            },
            store: raw::Store {
                nodes: words.db,
                idempotent_effect: words.idempotent_write,
            },
        },
        workload: raw::Workload::Open {
            normal: words.normal_traffic,
            peak: words.peak_traffic,
        },
        slos: vec![
            raw::Slo::Availability {
                objective: words.availability_objective,
                window: words.availability_window,
            },
            raw::Slo::Latency {
                threshold: words.latency_threshold,
                objective: words.latency_objective,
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
