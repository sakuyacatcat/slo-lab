mod validate;

pub use validate::validate;

use crate::value::{Attempts, Count, PerYear, Rate, Ratio, Seconds};

/// エンジンが読む仕様。`validate` だけが作る。
///
/// 中の struct も field を公開しない。組み立ても書き換えもコンパイルできない。
///
/// ```
/// use slo_model::unvalidated::{Pool, ServiceTime};
/// Pool { replicas: 0.0, concurrency: 1.0, service: ServiceTime::Fixed(1.0) };
/// ```
///
/// ```compile_fail,E0451
/// use slo_model::{Count, OutOfRange, Pool, Seconds, ServiceTime};
/// let (replicas, concurrency) = (Count::try_new(0)?, Count::try_new(1)?);
/// let service = ServiceTime::Fixed(Seconds::try_new(1.0)?);
/// Pool { replicas, concurrency, service };
/// # Ok::<(), OutOfRange>(())
/// ```
///
/// ```
/// fn slos(spec: &mut slo_model::Spec) {
///     let _ = spec.slos();
/// }
/// ```
///
/// ```compile_fail,E0616
/// fn slos(spec: &mut slo_model::Spec) {
///     spec.slos.clear();
/// }
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    stage: Stage,
    workload: Workload,
    slos: Vec<Slo>,
    faults: FaultBounds,
    scenarios: Vec<Scenario>,
    faults_per_year: Option<FaultsPerYear>,
    peak_share: Option<Ratio>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    delivery: Delivery,
    pool: Pool,
    store: Store,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Delivery {
    max_attempts: Attempts,
    redelivery: Redelivery,
    ack: AckOrder,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Redelivery {
    /// 送信から数える。
    ClientRetry { timeout: Seconds },
    /// 処理開始から数える。待ち行列の中では timeout しない。
    Visibility { timeout: Seconds },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AckOrder {
    /// `effect_at` は、処理時間のうち出力が Store に届くまでの割合。
    /// 0 は処理しながら書き出す。1 は最後にまとめて commit する。
    AfterEffect { effect_at: Ratio },
    /// 受け取った時点で ack する。effect は処理が終わったときに数える。
    BeforeEffect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pool {
    replicas: Count,
    concurrency: Count,
    service: ServiceTime,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ServiceTime {
    Exponential { mean: Seconds },
    Fixed(Seconds),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Store {
    nodes: StoreNodes,
    idempotent_effect: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StoreNodes {
    Single,
    Standby {
        replication: Replication,
        failover: Seconds,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Replication {
    Sync,
    Async { lag: Seconds },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Workload {
    /// 到着が続く。
    Open { normal: Rate, peak: Rate },
    /// 開始時刻に全量がある。
    Backlog { items: Count, start: Seconds },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slo {
    Availability {
        objective: Ratio,
        window: Seconds,
    },
    /// 母集団は到着した全 Item。失敗は閾値超えに数える。
    Latency {
        threshold: Seconds,
        objective: Ratio,
    },
    /// 全 Item が成功して終わる時刻。
    ///
    /// `on_time` は、期限に間に合う実行の割合の目標。障害の頻度と一緒に書くと、その割合を見積もって判定する (ADR-0048)。
    /// `None` は、どの場面でも間に合うことを求める。
    Completion {
        deadline: Seconds,
        on_time: Option<Ratio>,
    },
}

/// checker が調べる障害の回数の上限。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaultBounds {
    processor_crashes: Count,
    store_failures: Count,
}

/// 障害が 1 年に起きる見込みの回数。Availability を、障害の頻度から見積もるのに使う (ADR-0046)。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaultsPerYear {
    processor_crashes: PerYear,
    store_failures: PerYear,
}

/// simulator が走らせる場面。
#[derive(Clone, Debug, PartialEq)]
pub struct Scenario {
    load: Load,
    faults: Vec<TimedFault>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Load {
    Normal,
    Peak,
    Backlog,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimedFault {
    fault: Fault,
    at: FaultTime,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    ProcessorCrash,
    StoreFailure,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FaultTime {
    At(Seconds),
    /// 障害なしの実行時間を等分した各時刻で 1 回ずつ試し、最悪を採る。
    Sweep {
        points: Count,
    },
}

impl Spec {
    pub fn stage(&self) -> Stage {
        self.stage
    }

    pub fn workload(&self) -> Workload {
        self.workload
    }

    pub fn slos(&self) -> &[Slo] {
        &self.slos
    }

    pub fn faults(&self) -> FaultBounds {
        self.faults
    }

    pub fn scenarios(&self) -> &[Scenario] {
        &self.scenarios
    }

    /// 障害の頻度。書かれていなければ `None`。
    pub fn faults_per_year(&self) -> Option<FaultsPerYear> {
        self.faults_per_year
    }

    /// 時間のうち、ピークの負荷が占める割合。書かれていなければ `None`。
    /// Availability の見積もりで、通常とピークを 1 つに混ぜるのに使う (ADR-0049)。
    pub fn peak_share(&self) -> Option<Ratio> {
        self.peak_share
    }
}

impl Stage {
    pub fn delivery(self) -> Delivery {
        self.delivery
    }

    pub fn pool(self) -> Pool {
        self.pool
    }

    pub fn store(self) -> Store {
        self.store
    }
}

impl Delivery {
    pub fn max_attempts(self) -> Attempts {
        self.max_attempts
    }

    pub fn redelivery(self) -> Redelivery {
        self.redelivery
    }

    pub fn ack(self) -> AckOrder {
        self.ack
    }
}

impl Pool {
    pub fn replicas(self) -> Count {
        self.replicas
    }

    pub fn concurrency(self) -> Count {
        self.concurrency
    }

    pub fn service(self) -> ServiceTime {
        self.service
    }
}

impl Store {
    pub fn nodes(self) -> StoreNodes {
        self.nodes
    }

    pub fn idempotent_effect(self) -> bool {
        self.idempotent_effect
    }
}

impl FaultBounds {
    pub fn processor_crashes(self) -> Count {
        self.processor_crashes
    }

    pub fn store_failures(self) -> Count {
        self.store_failures
    }
}

impl FaultsPerYear {
    /// この障害が 1 年に起きる見込みの回数。
    pub fn of(self, fault: Fault) -> PerYear {
        match fault {
            Fault::ProcessorCrash => self.processor_crashes,
            Fault::StoreFailure => self.store_failures,
        }
    }
}

impl Scenario {
    pub fn load(&self) -> Load {
        self.load
    }

    pub fn faults(&self) -> &[TimedFault] {
        &self.faults
    }
}

impl TimedFault {
    pub fn fault(self) -> Fault {
        self.fault
    }

    pub fn at(self) -> FaultTime {
        self.at
    }
}
