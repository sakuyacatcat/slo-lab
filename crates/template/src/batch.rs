use slo_model::unvalidated as raw;
use slo_model::{
    Attempts, Count, Fault, Load, OutOfRange, Rate, Seconds, Spec, SpecError, validate, whole,
};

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
#[derive(Clone, Debug, PartialEq)]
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
    /// Storage に書き込む前に、Queue に ack を返す。返したあとで Worker が止まると、書き込みが失われる。
    pub ack_before_write: bool,
    /// Item の処理時間が、指数分布でばらつく。`false` は、どの Item も同じ時間で終わる。
    pub varying_service: bool,
    /// 走らせる場面。`None` は、障害なしと、Worker の停止を 8 通りの時刻で試す場面の 2 つ。
    /// 中身は `Spec` の検証が確かめる。
    pub scenarios: Option<Vec<raw::Scenario>>,
    /// 検査器が調べる障害の回数の上限。`None` は、Worker の停止 1 回、Storage の障害 0 回。
    pub faults: Option<raw::FaultBounds>,
    /// 期限に間に合う実行の割合の目標。`None` は、どの場面でも間に合うことを求める。中身は `Spec` の検証が確かめる。
    pub on_time: Option<f64>,
    /// 障害が 1 年に起きる見込みの回数。`None` は、見積もらない。中身は `Spec` の検証が確かめる。
    pub faults_per_year: Option<raw::FaultsPerYear>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BatchError {
    NoWorkers,
    /// checkpoint の間隔が、Worker 1 台の担当分を超える。
    CheckpointExceedsShare,
    InvalidSpec(Vec<SpecError>),
}

/// 場面を書かなかったときの場面。障害なしと、Worker の停止を 8 通りの時刻で試す場面。
fn default_scenarios() -> Vec<raw::Scenario> {
    vec![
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
    ]
}

/// 上限を書かなかったときの上限。Worker の停止 1 回、Storage の障害 0 回。
const DEFAULT_FAULTS: raw::FaultBounds = raw::FaultBounds {
    processor_crashes: 1.0,
    store_failures: 0.0,
};

pub fn batch(input: BatchInput) -> Result<Spec, BatchError> {
    if input.workers.get() == 0 {
        return Err(BatchError::NoWorkers);
    }
    let share = f64::from(input.records.get()) / f64::from(input.workers.get());
    // Worker 1 台の担当分を、いくつの Item に分けるか。checkpoint がなければ、担当分が 1 つの Item になる。
    let per_worker = match input.checkpoint_interval {
        None => 1,
        Some(interval) => {
            if f64::from(interval.get()) > share {
                return Err(BatchError::CheckpointExceedsShare);
            }
            // 担当分を、間隔以上の大きさの、同じ大きさの Item に分ける。端数は、Item に均して入れる。
            // 仕事の量は全量のままで、Item の数は Worker の数の倍数になる (ADR-0058)。
            let workers_times_interval = u64::from(input.workers.get()) * u64::from(interval.get());
            let whole = u64::from(input.records.get()) / workers_times_interval;
            u32::try_from(whole).unwrap_or(u32::MAX).max(1)
        }
    };
    let items = input.workers.get().saturating_mul(per_worker);
    let records_per_item = share / f64::from(per_worker);
    let service = records_per_item / input.records_per_second.get();
    let visibility_timeout = input
        .visibility_timeout
        .map_or_else(|| (1.1 * service).max(120.0), Seconds::get);

    validate(&raw::Spec {
        peak_share: None,
        faults_per_year: input.faults_per_year,
        stage: raw::Stage {
            delivery: raw::Delivery {
                max_attempts: input.max_attempts.get().into(),
                redelivery: raw::Redelivery::Visibility {
                    timeout: visibility_timeout,
                },
                ack: if input.ack_before_write {
                    raw::AckOrder::BeforeEffect
                } else {
                    // Worker は処理しながら Storage に書き出す。
                    raw::AckOrder::AfterEffect { effect_at: 0.0 }
                },
            },
            pool: raw::Pool {
                replicas: input.workers.get().into(),
                concurrency: 1.0,
                service: if input.varying_service {
                    raw::ServiceTime::Exponential { mean: service }
                } else {
                    raw::ServiceTime::Fixed(service)
                },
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
            on_time: input.on_time,
        }],
        faults: input.faults.unwrap_or(DEFAULT_FAULTS),
        scenarios: input.scenarios.unwrap_or_else(default_scenarios),
    })
    .map_err(BatchError::InvalidSpec)
}

/// `BatchInput` と同じ項目を、読んだままの数で持つ。画面から来た入力は、この形で渡す。
#[derive(Clone, Debug, PartialEq)]
pub struct BatchWords {
    pub records: f64,
    pub workers: f64,
    pub records_per_second: f64,
    /// `None` は checkpoint なし。
    pub checkpoint_interval: Option<f64>,
    pub start: f64,
    pub deadline: f64,
    /// `None` は、Item の処理時間の 1.1 倍と 120 秒の長いほう。
    pub visibility_timeout: Option<f64>,
    pub max_attempts: f64,
    pub idempotent_write: bool,
    pub ack_before_write: bool,
    pub varying_service: bool,
    /// `None` は、テンプレートの場面。
    pub scenarios: Option<Vec<raw::Scenario>>,
    /// `None` は、テンプレートの上限。
    pub faults: Option<raw::FaultBounds>,
    /// `None` は、どの場面でも間に合うことを求める。
    pub on_time: Option<f64>,
    /// `None` は、見積もらない。
    pub faults_per_year: Option<raw::FaultsPerYear>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchField {
    Records,
    Workers,
    RecordsPerSecond,
    CheckpointInterval,
    Start,
    Deadline,
    VisibilityTimeout,
    MaxAttempts,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BatchProblem {
    Value(OutOfRange),
    /// records の数として読めない。1 以上で `u32` に収まる整数ではない。
    NotRecords,
    /// 型は 0 を受け入れるが、この項目は受け入れない。
    Zero,
    /// checkpoint の間隔が、Worker 1 台の担当分を超える。
    ExceedsShare,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BatchWordsError {
    /// 入力の項目を断った。`BatchWords` の項目の順に並ぶ。
    Fields(Vec<(BatchField, BatchProblem)>),
    /// 項目はどれも読めたが、作った `Spec` が検証を通らない。
    Spec(Vec<SpecError>),
}

/// 画面を開いた直後に出す batch の入力。`docs/design.md` の batch の表の構成である。
///
/// 100 万 records を Worker 3 台が 1,000 records ごとの checkpoint で処理する。00:30 に始まり、期限は 06:00。
pub fn default_batch() -> BatchWords {
    BatchWords {
        records: 1_000_000.0,
        workers: 3.0,
        records_per_second: 30.0,
        checkpoint_interval: Some(1_000.0),
        start: 1_800.0,
        deadline: 21_600.0,
        visibility_timeout: None,
        max_attempts: 5.0,
        idempotent_write: true,
        ack_before_write: false,
        varying_service: false,
        scenarios: None,
        faults: None,
        on_time: None,
        faults_per_year: None,
    }
}

/// 読んだままの数を、項目ごとに確かめてから `batch` に渡す。断った項目は、すべて並べる。
pub fn batch_from_words(words: &BatchWords) -> Result<Spec, BatchWordsError> {
    let mut problems = Vec::new();
    let mut keep = |field, problem: Option<BatchProblem>| {
        problems.extend(problem.map(|problem| (field, problem)));
    };
    let records = whole_records(words.records);
    let workers = value(
        whole(words.workers).ok_or(OutOfRange::Count),
        Count::try_new,
    );
    let rate = value(Ok(words.records_per_second), Rate::try_new);
    let checkpoint_interval = words.checkpoint_interval.map(whole_records).transpose();
    let start = value(Ok(words.start), Seconds::try_new);
    let deadline = value(Ok(words.deadline), Seconds::try_new);
    let visibility_timeout = words
        .visibility_timeout
        .map(|timeout| value(Ok(timeout), Seconds::try_new))
        .transpose();
    let max_attempts = value(
        whole(words.max_attempts).ok_or(OutOfRange::Attempts),
        Attempts::try_new,
    );
    keep(BatchField::Records, records.err());
    keep(BatchField::Workers, workers.err());
    keep(BatchField::RecordsPerSecond, rate.err());
    keep(BatchField::CheckpointInterval, checkpoint_interval.err());
    keep(BatchField::Start, start.err());
    keep(BatchField::Deadline, deadline.err());
    keep(BatchField::VisibilityTimeout, visibility_timeout.err());
    keep(BatchField::MaxAttempts, max_attempts.err());
    let (
        Ok(records),
        Ok(workers),
        Ok(records_per_second),
        Ok(checkpoint_interval),
        Ok(start),
        Ok(deadline),
        Ok(visibility_timeout),
        Ok(max_attempts),
    ) = (
        records,
        workers,
        rate,
        checkpoint_interval,
        start,
        deadline,
        visibility_timeout,
        max_attempts,
    )
    else {
        return Err(BatchWordsError::Fields(problems));
    };
    let input = BatchInput {
        records,
        workers,
        records_per_second,
        checkpoint_interval,
        start,
        deadline,
        visibility_timeout,
        max_attempts,
        idempotent_write: words.idempotent_write,
        ack_before_write: words.ack_before_write,
        varying_service: words.varying_service,
        scenarios: words.scenarios.clone(),
        faults: words.faults,
        on_time: words.on_time,
        faults_per_year: words.faults_per_year,
    };
    batch(input).map_err(|error| match error {
        BatchError::NoWorkers => {
            BatchWordsError::Fields(vec![(BatchField::Workers, BatchProblem::Zero)])
        }
        BatchError::CheckpointExceedsShare => BatchWordsError::Fields(vec![(
            BatchField::CheckpointInterval,
            BatchProblem::ExceedsShare,
        )]),
        BatchError::InvalidSpec(errors) => BatchWordsError::Spec(errors),
    })
}

fn whole_records(number: f64) -> Result<Records, BatchProblem> {
    whole(number)
        .and_then(|records| Records::try_new(records).ok())
        .ok_or(BatchProblem::NotRecords)
}

fn value<N, T>(
    number: Result<N, OutOfRange>,
    try_new: impl Fn(N) -> Result<T, OutOfRange>,
) -> Result<T, BatchProblem> {
    number.and_then(try_new).map_err(BatchProblem::Value)
}
