use slo_model::unvalidated as raw;
use slo_model::{Attempts, Count, Fault, Load, Rate, Seconds, Spec, SpecError, validate};

/// records の数。1 以上。`Count` の上限を超えてよい。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Records(u32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZeroRecords;

impl Records {
    pub fn try_new(value: u32) -> Result<Records, ZeroRecords> {
        if value == 0 {
            Err(ZeroRecords)
        } else {
            Ok(Records(value))
        }
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

/// Queue から Worker が取り出し、Storage に書き込む構成。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BatchInput {
    pub records: Records,
    pub workers: Count,
    /// Worker 1 台が 1 秒に処理する records の数。
    pub records_per_second: Rate,
    /// `None` は checkpoint なし。Worker 1 台の担当分が 1 つの Item になる。
    pub checkpoint_interval: Option<Records>,
    /// `deadline` と同じ原点 (その日の 0 時) から数える。
    pub start: Seconds,
    pub deadline: Seconds,
    /// `None` は、Item の処理時間の 1.1 倍と 120 秒の長いほう。
    pub visibility_timeout: Option<Seconds>,
    /// 初回を含む受信回数の上限。
    pub max_attempts: Attempts,
    pub idempotent_write: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BatchError {
    NoWorkers,
    /// checkpoint の間隔が、Worker 1 台の担当分を超える。
    CheckpointExceedsShare,
    InvalidSpec(Vec<SpecError>),
}

pub fn batch(input: BatchInput) -> Result<Spec, BatchError> {
    if input.workers.get() == 0 {
        return Err(BatchError::NoWorkers);
    }
    let share = f64::from(input.records.get()) / f64::from(input.workers.get());
    let (items, records_per_item) = match input.checkpoint_interval {
        None => (input.workers.get(), share),
        Some(interval) => {
            let records_per_item = f64::from(interval.get());
            if records_per_item > share {
                return Err(BatchError::CheckpointExceedsShare);
            }
            (
                input.records.get().div_ceil(interval.get()),
                records_per_item,
            )
        }
    };
    let service = records_per_item / input.records_per_second.get();
    let visibility_timeout = input
        .visibility_timeout
        .map_or_else(|| (1.1 * service).max(120.0), Seconds::get);

    validate(&raw::Spec {
        stage: raw::Stage {
            delivery: raw::Delivery {
                max_attempts: input.max_attempts.get().into(),
                redelivery: raw::Redelivery::Visibility {
                    timeout: visibility_timeout,
                },
                // Worker は処理しながら Storage に書き出す。
                ack: raw::AckOrder::AfterEffect { effect_at: 0.0 },
            },
            pool: raw::Pool {
                replicas: input.workers.get().into(),
                concurrency: 1.0,
                service: raw::ServiceTime::Fixed(service),
            },
            store: raw::Store {
                nodes: raw::StoreNodes::Standby {
                    replication: raw::Replication::Sync,
                    failover: 0.0,
                },
                idempotent_effect: input.idempotent_write,
            },
        },
        workload: raw::Workload::Backlog {
            items: items.into(),
            start: input.start.get(),
        },
        slos: vec![raw::Slo::Completion {
            deadline: input.deadline.get(),
        }],
        faults: raw::FaultBounds {
            processor_crashes: 1.0,
            store_failures: 0.0,
        },
        scenarios: vec![
            raw::Scenario {
                load: Load::Backlog,
                faults: Vec::new(),
            },
            raw::Scenario {
                load: Load::Backlog,
                faults: vec![raw::TimedFault {
                    fault: Fault::ProcessorCrash,
                    at: raw::FaultTime::Sweep { points: 8.0 },
                }],
            },
        ],
    })
    .map_err(BatchError::InvalidSpec)
}
