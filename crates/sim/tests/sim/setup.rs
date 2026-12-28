use proptest::test_runner::{Config, RngSeed};
use slo_model::unvalidated as raw;
use slo_model::{Fault, Load, Seconds, Spec, validate};
use slo_sim::{Completion, Counts, Incident, RunLimit, Simulated, simulate};

pub const CRASH: Fault = Fault::ProcessorCrash;
pub const STORE: Fault = Fault::StoreFailure;

pub const SYNC: raw::StoreNodes = raw::StoreNodes::Standby {
    replication: raw::Replication::Sync,
    failover: 30.0,
};

/// 環境変数 `PROPTEST_RNG_SEED` と `PROPTEST_CASES` は、この設定より優先される。
pub fn config() -> Config {
    Config {
        rng_seed: RngSeed::Fixed(20_261_225),
        failure_persistence: None,
        ..Config::default()
    }
}

pub fn at(fault: Fault, time: f64) -> raw::TimedFault {
    let at = raw::FaultTime::At(time);
    raw::TimedFault { fault, at }
}

pub fn sweep(fault: Fault, points: u32) -> raw::TimedFault {
    let at = raw::FaultTime::Sweep {
        points: points.into(),
    };
    raw::TimedFault { fault, at }
}

pub fn latency(threshold: f64) -> raw::Slo {
    raw::Slo::Latency {
        threshold,
        objective: 0.99,
    }
}

fn spec(stage: raw::Stage, workload: raw::Workload) -> raw::Spec {
    raw::Spec {
        peak_share: None,
        faults_per_year: None,
        stage,
        workload,
        slos: Vec::new(),
        faults: raw::FaultBounds {
            processor_crashes: 9.0,
            store_failures: 9.0,
        },
        scenarios: Vec::new(),
    }
}

/// プロトタイプの Web の構成。App 3 台、処理能力は 450 req/s、retry は 1 回。
pub fn web() -> raw::Spec {
    let stage = raw::Stage {
        delivery: raw::Delivery {
            max_attempts: 2.0,
            redelivery: raw::Redelivery::ClientRetry { timeout: 1.0 },
            ack: raw::AckOrder::AfterEffect { effect_at: 0.8 },
        },
        pool: raw::Pool {
            replicas: 3.0,
            concurrency: 3.0,
            service: raw::ServiceTime::Exponential { mean: 0.02 },
        },
        store: raw::Store {
            nodes: SYNC,
            idempotent_effect: true,
        },
    };
    let workload = raw::Workload::Open {
        normal: 200.0,
        peak: 450.0,
    };
    raw::Spec {
        slos: vec![latency(0.3)],
        ..spec(stage, workload)
    }
}

/// 手で計算できる構成。時刻 1,000 に始まり、1 件に 100 秒かかる。50 秒で effect が Store に届く。
/// 処理役は 2 台で、1 件ずつ処理する。処理開始から 150 秒で再送し、3 回まで届ける。
pub fn backlog(items: u32) -> raw::Spec {
    let stage = raw::Stage {
        delivery: raw::Delivery {
            max_attempts: 3.0,
            redelivery: raw::Redelivery::Visibility { timeout: 150.0 },
            ack: raw::AckOrder::AfterEffect { effect_at: 0.5 },
        },
        pool: raw::Pool {
            replicas: 2.0,
            concurrency: 1.0,
            service: raw::ServiceTime::Fixed(100.0),
        },
        store: raw::Store {
            nodes: SYNC,
            idempotent_effect: false,
        },
    };
    let workload = raw::Workload::Backlog {
        items: items.into(),
        start: 1_000.0,
    };
    spec(stage, workload)
}

pub fn validated(spec: &raw::Spec) -> Spec {
    validate(spec).expect("規則を満たす構成")
}

/// 負荷 `load` で `faults` が起きる場面だけを持つ `Spec` にして走らせる。
fn run(
    mut spec: raw::Spec,
    load: Load,
    faults: &[raw::TimedFault],
    seed: u32,
    limit: RunLimit,
) -> Simulated {
    let faults = faults.to_vec();
    spec.scenarios = vec![raw::Scenario { load, faults }];
    let results = simulate(&validated(&spec), seed, limit);
    let [result] = <[_; 1]>::try_from(results).expect("場面は 1 つ");
    result
}

/// 固定の処理時間しか使わない構成なので、seed は結果に影響しない。
pub fn run_backlog(spec: &raw::Spec, faults: &[raw::TimedFault]) -> (Counts, Completion) {
    match run(spec.clone(), Load::Backlog, faults, 1, RunLimit::OPEN) {
        Simulated::Backlog {
            counts, completion, ..
        } => (counts, completion),
        Simulated::Open { .. } => panic!("Backlog の結果が返る"),
    }
}

/// 完了がいちばん遅くなった組の、`Sweep` の障害の時刻。
pub fn worst_fault_times(spec: &raw::Spec, faults: &[raw::TimedFault]) -> Vec<f64> {
    match run(spec.clone(), Load::Backlog, faults, 1, RunLimit::OPEN) {
        Simulated::Backlog {
            worst_fault_times, ..
        } => worst_fault_times.into_iter().map(Seconds::get).collect(),
        Simulated::Open { .. } => panic!("Backlog の結果が返る"),
    }
}

/// `Sweep` の時刻の組ごとの完了。試した順。
pub fn swept(spec: &raw::Spec, faults: &[raw::TimedFault]) -> Vec<Completion> {
    match run(spec.clone(), Load::Backlog, faults, 1, RunLimit::OPEN) {
        Simulated::Backlog { swept, .. } => swept,
        Simulated::Open { .. } => panic!("Backlog の結果が返る"),
    }
}

pub struct OpenRun {
    pub observed_seconds: u32,
    pub counts: Counts,
    pub incident: Option<Incident>,
}

pub fn run_open(
    spec: &raw::Spec,
    load: Load,
    faults: &[raw::TimedFault],
    seed: u32,
    limit: RunLimit,
) -> OpenRun {
    match run(spec.clone(), load, faults, seed, limit) {
        Simulated::Open {
            observed_seconds,
            counts,
            incident,
        } => OpenRun {
            observed_seconds,
            counts,
            incident,
        },
        Simulated::Backlog { .. } => panic!("Open の結果が返る"),
    }
}

/// `web` の通常の負荷は毎秒 200 件なので、件数の上限には届かない。
pub fn seconds(limit: u32) -> RunLimit {
    seconds_at(limit, 200)
}

/// 毎秒 `rate` 件までの負荷を `limit` 秒走らせる上限。件数の上限は平均の 1.25 倍で、届かない。
///
/// 件数も絞るのは、時計が壊れたテストを早く終わらせるため。
pub fn seconds_at(limit: u32, rate: u32) -> RunLimit {
    RunLimit::try_new(limit, limit * rate * 5 / 4).expect("OPEN 以下")
}

/// どの構成が回復するにも足りる長さ。`OPEN` より短いので、壊れて回復しなくなったテストも早く終わる。
pub const ROOMY: u32 = 450;

pub fn done_at(time: f64) -> Completion {
    Completion::At(Seconds::try_new(time).expect("365 日以内"))
}
