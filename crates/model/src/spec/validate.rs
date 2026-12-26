use super::{
    AckOrder, Delivery, Fault, FaultBounds, FaultTime, Load, Pool, Redelivery, Replication,
    Scenario, ServiceTime, Slo, Spec, Stage, Store, StoreNodes, TimedFault, Workload,
};
use crate::error::{Segment, SpecError, Violation};
use crate::unvalidated as raw;
use crate::value::{Attempts, Count, OutOfRange, Rate, Ratio, Seconds};

type Result<T, E = Vec<SpecError>> = std::result::Result<T, E>;

/// 最初の誤りで止まらず、見つけた誤りをすべて返す。
pub fn validate(spec: &raw::Spec) -> Result<Spec, Vec<SpecError>> {
    let stage = field("stage", check_stage(spec.stage));
    let workload = field("workload", check_workload(spec.workload));
    let slos = field(
        "slos",
        each(&spec.slos, |slo| check_slo(*slo, spec.workload)),
    );
    let faults = field("faults", check_fault_bounds(spec.faults));
    let scenarios = field("scenarios", check_scenarios(spec));
    both(stage, both(workload, both(slos, both(faults, scenarios)))).map(
        |(stage, (workload, (slos, (faults, scenarios))))| Spec {
            stage,
            workload,
            slos,
            faults,
            scenarios,
        },
    )
}

fn check_stage(stage: raw::Stage) -> Result<Stage> {
    let delivery = field("delivery", check_delivery(stage.delivery));
    let pool = field("pool", check_pool(stage.pool));
    let store = field("store", check_store(stage.store));
    both(delivery, both(pool, store)).map(|(delivery, (pool, store))| Stage {
        delivery,
        pool,
        store,
    })
}

fn check_delivery(delivery: raw::Delivery) -> Result<Delivery> {
    let max_attempts = field("max_attempts", attempts(delivery.max_attempts));
    let redelivery = field("redelivery", check_redelivery(delivery.redelivery));
    let ack = field("ack", check_ack(delivery.ack));
    both(max_attempts, both(redelivery, ack)).map(|(max_attempts, (redelivery, ack))| Delivery {
        max_attempts,
        redelivery,
        ack,
    })
}

fn check_redelivery(redelivery: raw::Redelivery) -> Result<Redelivery> {
    match redelivery {
        raw::Redelivery::ClientRetry { timeout } => field("timeout", nonzero_seconds(timeout))
            .map(|timeout| Redelivery::ClientRetry { timeout }),
        raw::Redelivery::Visibility { timeout } => field("timeout", nonzero_seconds(timeout))
            .map(|timeout| Redelivery::Visibility { timeout }),
    }
}

fn check_ack(ack: raw::AckOrder) -> Result<AckOrder> {
    match ack {
        raw::AckOrder::AfterEffect { effect_at } => {
            field("effect_at", value(Ratio::try_new(effect_at)))
                .map(|effect_at| AckOrder::AfterEffect { effect_at })
        }
        raw::AckOrder::BeforeEffect => Ok(AckOrder::BeforeEffect),
    }
}

fn check_pool(pool: raw::Pool) -> Result<Pool> {
    let replicas = field("replicas", nonzero_count(pool.replicas));
    let concurrency = field("concurrency", nonzero_count(pool.concurrency));
    let service = field("service", check_service(pool.service));
    both(replicas, both(concurrency, service)).map(|(replicas, (concurrency, service))| Pool {
        replicas,
        concurrency,
        service,
    })
}

fn check_service(service: raw::ServiceTime) -> Result<ServiceTime> {
    match service {
        raw::ServiceTime::Exponential { mean } => {
            field("mean", nonzero_seconds(mean)).map(|mean| ServiceTime::Exponential { mean })
        }
        raw::ServiceTime::Fixed(time) => nonzero_seconds(time).map(ServiceTime::Fixed),
    }
}

fn check_store(store: raw::Store) -> Result<Store> {
    field("nodes", check_nodes(store.nodes)).map(|nodes| Store {
        nodes,
        idempotent_effect: store.idempotent_effect,
    })
}

fn check_nodes(nodes: raw::StoreNodes) -> Result<StoreNodes> {
    match nodes {
        raw::StoreNodes::Single => Ok(StoreNodes::Single),
        raw::StoreNodes::Standby {
            replication,
            failover,
        } => both(
            field("replication", check_replication(replication)),
            field("failover", value(Seconds::try_new(failover))),
        )
        .map(|(replication, failover)| StoreNodes::Standby {
            replication,
            failover,
        }),
    }
}

fn check_replication(replication: raw::Replication) -> Result<Replication> {
    match replication {
        raw::Replication::Sync => Ok(Replication::Sync),
        raw::Replication::Async { lag } => {
            field("lag", value(Seconds::try_new(lag))).map(|lag| Replication::Async { lag })
        }
    }
}

fn check_workload(workload: raw::Workload) -> Result<Workload> {
    match workload {
        raw::Workload::Open { normal, peak } => both(
            field("normal", value(Rate::try_new(normal))),
            field("peak", value(Rate::try_new(peak))),
        )
        .and_then(|(normal, peak)| {
            if peak.get() < normal.get() {
                field("peak", reject(Violation::PeakBelowNormal))
            } else {
                Ok(Workload::Open { normal, peak })
            }
        }),
        raw::Workload::Backlog { items, start } => both(
            field("items", nonzero_count(items)),
            field("start", value(Seconds::try_new(start))),
        )
        .map(|(items, start)| Workload::Backlog { items, start }),
    }
}

fn check_slo(slo: raw::Slo, workload: raw::Workload) -> Result<Slo> {
    match slo {
        // 予算は到着率と期間の積なので、到着率のない Backlog では決まらない。
        raw::Slo::Availability { objective, window } => both(
            only_open(workload),
            both(
                field("objective", value(Ratio::try_new(objective))),
                field("window", nonzero_seconds(window)),
            ),
        )
        .map(|((), (objective, window))| Slo::Availability { objective, window }),
        raw::Slo::Latency {
            threshold,
            objective,
        } => both(
            field("threshold", nonzero_seconds(threshold)),
            field("objective", value(Ratio::try_new(objective))),
        )
        .map(|(threshold, objective)| Slo::Latency {
            threshold,
            objective,
        }),
        // 到着が続く Open では、全 Item が終わる時刻がない。
        raw::Slo::Completion { deadline } => both(
            only_backlog(workload),
            field("deadline", nonzero_seconds(deadline)),
        )
        .map(|((), deadline)| Slo::Completion { deadline }),
    }
}

fn check_fault_bounds(bounds: raw::FaultBounds) -> Result<FaultBounds> {
    both(
        field("processor_crashes", count(bounds.processor_crashes)),
        field("store_failures", count(bounds.store_failures)),
    )
    .map(|(processor_crashes, store_failures)| FaultBounds {
        processor_crashes,
        store_failures,
    })
}

fn check_scenarios(spec: &raw::Spec) -> Result<Vec<Scenario>> {
    if spec.scenarios.is_empty() && !spec.slos.is_empty() {
        return reject(Violation::NoScenario);
    }
    each(&spec.scenarios, |scenario| {
        check_scenario(scenario, spec.workload, spec.faults)
    })
}

fn check_scenario(
    scenario: &raw::Scenario,
    workload: raw::Workload,
    bounds: raw::FaultBounds,
) -> Result<Scenario> {
    let load = field("load", check_load(scenario.load, workload));
    let within_bounds = field(
        "faults",
        both(
            at_most(
                bounds.processor_crashes,
                Fault::ProcessorCrash,
                &scenario.faults,
            ),
            at_most(bounds.store_failures, Fault::StoreFailure, &scenario.faults),
        ),
    );
    let faults = field(
        "faults",
        each(&scenario.faults, |fault| {
            check_timed_fault(*fault, workload)
        }),
    );
    both(load, both(within_bounds, faults)).map(|(load, (_, faults))| Scenario { load, faults })
}

fn check_load(load: Load, workload: raw::Workload) -> Result<Load> {
    match load {
        Load::Normal | Load::Peak => only_open(workload),
        Load::Backlog => only_backlog(workload),
    }
    .map(|()| load)
}

fn at_most(limit: f64, fault: Fault, faults: &[raw::TimedFault]) -> Result<()> {
    // 上限そのものの誤りは `check_fault_bounds` が返す。ここでは比べる相手がない。
    let Ok(limit) = count(limit) else {
        return Ok(());
    };
    // 上限から 1 つずつ引く。引けなくなったら、上限を超えている。
    faults
        .iter()
        .filter(|timed| timed.fault == fault)
        .try_fold(limit.get(), |left, _| left.checked_sub(1))
        .map_or_else(|| reject(Violation::FaultsExceedBounds(fault)), |_| Ok(()))
}

fn check_timed_fault(timed: raw::TimedFault, workload: raw::Workload) -> Result<TimedFault> {
    field("at", check_fault_time(timed.at, workload)).map(|at| TimedFault {
        fault: timed.fault,
        at,
    })
}

fn check_fault_time(at: raw::FaultTime, workload: raw::Workload) -> Result<FaultTime> {
    match at {
        raw::FaultTime::At(time) => value(Seconds::try_new(time)).map(FaultTime::At),
        // 到着が続く Open では、等分する実行時間が決まらない。
        raw::FaultTime::Sweep { points } => both(
            only_backlog(workload),
            field("points", nonzero_count(points)),
        )
        .map(|((), points)| FaultTime::Sweep { points }),
    }
}

fn only_open(workload: raw::Workload) -> Result<()> {
    match workload {
        raw::Workload::Open { .. } => Ok(()),
        raw::Workload::Backlog { .. } => reject(Violation::WorkloadMismatch),
    }
}

fn only_backlog(workload: raw::Workload) -> Result<()> {
    match workload {
        raw::Workload::Open { .. } => reject(Violation::WorkloadMismatch),
        raw::Workload::Backlog { .. } => Ok(()),
    }
}

fn nonzero_seconds(seconds: f64) -> Result<Seconds> {
    if seconds == 0.0 {
        reject(Violation::Zero)
    } else {
        value(Seconds::try_new(seconds))
    }
}

fn nonzero_count(number: f64) -> Result<Count> {
    if number == 0.0 {
        reject(Violation::Zero)
    } else {
        count(number)
    }
}

fn count(number: f64) -> Result<Count> {
    value(
        whole(number)
            .ok_or(OutOfRange::Count)
            .and_then(Count::try_new),
    )
}

fn attempts(number: f64) -> Result<Attempts> {
    value(
        whole(number)
            .ok_or(OutOfRange::Attempts)
            .and_then(Attempts::try_new),
    )
}

/// `u32` のどれかと等しい数だけを、その整数にする。
fn whole(number: f64) -> Option<u32> {
    // `f64` を `u32` に直す手段は `as` しかない。`number` 以下で最大の整数を、上の桁から決める。
    let floor = (0..u32::BITS).rev().fold(0, |floor, bit| {
        let next = floor + (1 << bit);
        if f64::from(next) <= number {
            next
        } else {
            floor
        }
    });
    (f64::from(floor) == number).then_some(floor)
}

fn value<T>(value: Result<T, OutOfRange>) -> Result<T> {
    value.or_else(|out_of_range| reject(Violation::Value(out_of_range)))
}

fn reject<T>(violation: Violation) -> Result<T> {
    Err(vec![SpecError::here(violation)])
}

fn field<T>(name: &'static str, checked: Result<T>) -> Result<T> {
    within(Segment::Field(name), checked)
}

fn within<T>(segment: Segment, checked: Result<T>) -> Result<T> {
    checked.map_err(|errors| {
        errors
            .into_iter()
            .map(|error| error.within(segment))
            .collect()
    })
}

fn each<R, T>(items: &[R], check: impl Fn(&R) -> Result<T>) -> Result<Vec<T>> {
    let mut values = Vec::new();
    let mut errors = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match within(Segment::Index(index), check(item)) {
            Ok(value) => values.push(value),
            Err(more) => errors.extend(more),
        }
    }
    if errors.is_empty() {
        Ok(values)
    } else {
        Err(errors)
    }
}

/// どちらにも誤りがあれば、両方の分を返す。
fn both<A, B>(a: Result<A>, b: Result<B>) -> Result<(A, B)> {
    match (a, b) {
        (Ok(a), Ok(b)) => Ok((a, b)),
        (Ok(_), Err(errors)) | (Err(errors), Ok(_)) => Err(errors),
        (Err(mut errors), Err(more)) => {
            errors.extend(more);
            Err(errors)
        }
    }
}
