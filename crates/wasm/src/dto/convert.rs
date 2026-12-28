//! コアの型との変換。項目を写すだけにする。

use slo_assess as assess;
use slo_check as check;
use slo_kernel as kernel;
use slo_model as model;
use slo_model::unvalidated as raw;
use slo_sim as sim;
use slo_template as template;

use super::{
    AckOrder, Action, Assumption, AssumptionKind, Basis, BatchInput, CheckOutcome, CheckOutcomes,
    Completion, Counts, Delivery, Estimate, Evidence, Fault, FaultBounds, FaultTime, FaultsPerYear,
    Finding, Incident, IncidentAllowance, Load, Number, Observed, Pool, Quantity, Recovery,
    Redelivery, Replication, Requirement, Scenario, SceneVerdict, ServiceTime, Simulated, Slo,
    Spec, SpecError, Stage, Store, StoreNodes, Tested, TimedFault, Unsteady, ValueType, Verdict,
    Violation, Within, Workload,
};

impl From<f64> for Number {
    /// 整数に等しい数は、整数として書き出す。
    fn from(number: f64) -> Number {
        model::whole(number).map_or(Number::Float(number), Number::Integer)
    }
}

impl From<BatchInput> for template::BatchWords {
    fn from(input: BatchInput) -> template::BatchWords {
        template::BatchWords {
            records: input.records.into(),
            workers: input.workers.into(),
            records_per_second: input.records_per_second,
            checkpoint_interval: input.checkpoint_interval.map(Into::into),
            start: input.start,
            deadline: input.deadline,
            visibility_timeout: input.visibility_timeout,
            max_attempts: input.max_attempts.into(),
            idempotent_write: input.idempotent_write,
            ack_before_write: input.ack_before_write,
            varying_service: input.varying_service,
            scenarios: input
                .scenarios
                .map(|scenarios| scenarios.into_iter().map(Into::into).collect()),
            faults: input.faults.map(Into::into),
            on_time: input.on_time,
            faults_per_year: input.faults_per_year.map(Into::into),
        }
    }
}

/// 場所は、`BatchInput` の field の名前。
impl From<(template::BatchField, template::BatchProblem)> for SpecError {
    fn from((field, problem): (template::BatchField, template::BatchProblem)) -> SpecError {
        let path = match field {
            template::BatchField::Records => "records",
            template::BatchField::Workers => "workers",
            template::BatchField::RecordsPerSecond => "records_per_second",
            template::BatchField::CheckpointInterval => "checkpoint_interval",
            template::BatchField::Start => "start",
            template::BatchField::Deadline => "deadline",
            template::BatchField::VisibilityTimeout => "visibility_timeout",
            template::BatchField::MaxAttempts => "max_attempts",
        };
        let violation = match problem {
            template::BatchProblem::Value(expected) => Violation::OutOfRange {
                expected: expected.into(),
            },
            template::BatchProblem::NotRecords => Violation::OutOfRange {
                expected: ValueType::Records,
            },
            template::BatchProblem::Zero => Violation::Zero,
            template::BatchProblem::ExceedsShare => Violation::ExceedsShare,
        };
        SpecError {
            path: path.to_owned(),
            violation,
        }
    }
}

impl From<Number> for f64 {
    fn from(number: Number) -> f64 {
        match number {
            Number::Integer(integer) => integer.into(),
            Number::Float(float) => float,
        }
    }
}

impl From<Spec> for raw::Spec {
    fn from(spec: Spec) -> raw::Spec {
        raw::Spec {
            peak_share: spec.peak_share,
            faults_per_year: spec.faults_per_year.map(Into::into),
            stage: spec.stage.into(),
            workload: spec.workload.into(),
            slos: spec.slos.into_iter().map(Into::into).collect(),
            faults: spec.faults.into(),
            scenarios: spec.scenarios.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<Stage> for raw::Stage {
    fn from(stage: Stage) -> raw::Stage {
        raw::Stage {
            delivery: stage.delivery.into(),
            pool: stage.pool.into(),
            store: stage.store.into(),
        }
    }
}

impl From<Delivery> for raw::Delivery {
    fn from(delivery: Delivery) -> raw::Delivery {
        raw::Delivery {
            max_attempts: delivery.max_attempts.into(),
            redelivery: delivery.redelivery.into(),
            ack: delivery.ack.into(),
        }
    }
}

impl From<Redelivery> for raw::Redelivery {
    fn from(redelivery: Redelivery) -> raw::Redelivery {
        match redelivery {
            Redelivery::ClientRetry { timeout } => raw::Redelivery::ClientRetry { timeout },
            Redelivery::Visibility { timeout } => raw::Redelivery::Visibility { timeout },
        }
    }
}

impl From<AckOrder> for raw::AckOrder {
    fn from(ack: AckOrder) -> raw::AckOrder {
        match ack {
            AckOrder::AfterEffect { effect_at } => raw::AckOrder::AfterEffect { effect_at },
            AckOrder::BeforeEffect => raw::AckOrder::BeforeEffect,
        }
    }
}

impl From<Pool> for raw::Pool {
    fn from(pool: Pool) -> raw::Pool {
        raw::Pool {
            replicas: pool.replicas.into(),
            concurrency: pool.concurrency.into(),
            service: pool.service.into(),
        }
    }
}

impl From<ServiceTime> for raw::ServiceTime {
    fn from(service: ServiceTime) -> raw::ServiceTime {
        match service {
            ServiceTime::Exponential { mean } => raw::ServiceTime::Exponential { mean },
            ServiceTime::Fixed { time } => raw::ServiceTime::Fixed(time),
        }
    }
}

impl From<Store> for raw::Store {
    fn from(store: Store) -> raw::Store {
        raw::Store {
            nodes: store.nodes.into(),
            idempotent_effect: store.idempotent_effect,
        }
    }
}

impl From<StoreNodes> for raw::StoreNodes {
    fn from(nodes: StoreNodes) -> raw::StoreNodes {
        match nodes {
            StoreNodes::Single => raw::StoreNodes::Single,
            StoreNodes::Standby {
                replication,
                failover,
            } => raw::StoreNodes::Standby {
                replication: replication.into(),
                failover,
            },
        }
    }
}

impl From<Replication> for raw::Replication {
    fn from(replication: Replication) -> raw::Replication {
        match replication {
            Replication::Sync => raw::Replication::Sync,
            Replication::Async { lag } => raw::Replication::Async { lag },
        }
    }
}

impl From<Workload> for raw::Workload {
    fn from(workload: Workload) -> raw::Workload {
        match workload {
            Workload::Open { normal, peak } => raw::Workload::Open { normal, peak },
            Workload::Backlog { items, start } => raw::Workload::Backlog {
                items: items.into(),
                start,
            },
        }
    }
}

impl From<Slo> for raw::Slo {
    fn from(slo: Slo) -> raw::Slo {
        match slo {
            Slo::Availability { objective, window } => raw::Slo::Availability { objective, window },
            Slo::Latency {
                threshold,
                objective,
            } => raw::Slo::Latency {
                threshold,
                objective,
            },
            Slo::Completion { deadline, on_time } => raw::Slo::Completion { deadline, on_time },
        }
    }
}

impl From<FaultsPerYear> for raw::FaultsPerYear {
    fn from(rates: FaultsPerYear) -> raw::FaultsPerYear {
        raw::FaultsPerYear {
            processor_crashes: rates.processor_crashes,
            store_failures: rates.store_failures,
        }
    }
}

impl From<FaultBounds> for raw::FaultBounds {
    fn from(bounds: FaultBounds) -> raw::FaultBounds {
        raw::FaultBounds {
            processor_crashes: bounds.processor_crashes.into(),
            store_failures: bounds.store_failures.into(),
        }
    }
}

impl From<Scenario> for raw::Scenario {
    fn from(scenario: Scenario) -> raw::Scenario {
        raw::Scenario {
            load: scenario.load.into(),
            faults: scenario.faults.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<Load> for model::Load {
    fn from(load: Load) -> model::Load {
        match load {
            Load::Normal => model::Load::Normal,
            Load::Peak => model::Load::Peak,
            Load::Backlog => model::Load::Backlog,
        }
    }
}

impl From<TimedFault> for raw::TimedFault {
    fn from(timed: TimedFault) -> raw::TimedFault {
        raw::TimedFault {
            fault: timed.fault.into(),
            at: timed.at.into(),
        }
    }
}

impl From<Fault> for model::Fault {
    fn from(fault: Fault) -> model::Fault {
        match fault {
            Fault::ProcessorCrash => model::Fault::ProcessorCrash,
            Fault::StoreFailure => model::Fault::StoreFailure,
        }
    }
}

impl From<FaultTime> for raw::FaultTime {
    fn from(at: FaultTime) -> raw::FaultTime {
        match at {
            FaultTime::At { time } => raw::FaultTime::At(time),
            FaultTime::Sweep { points } => raw::FaultTime::Sweep {
                points: points.into(),
            },
        }
    }
}

impl From<&model::Spec> for Spec {
    fn from(spec: &model::Spec) -> Spec {
        Spec {
            stage: spec.stage().into(),
            workload: spec.workload().into(),
            slos: spec.slos().iter().copied().map(Into::into).collect(),
            faults: spec.faults().into(),
            scenarios: spec.scenarios().iter().map(Into::into).collect(),
            faults_per_year: spec.faults_per_year().map(|rates| FaultsPerYear {
                processor_crashes: rates.of(model::Fault::ProcessorCrash).get(),
                store_failures: rates.of(model::Fault::StoreFailure).get(),
            }),
            peak_share: spec.peak_share().map(model::Ratio::get),
        }
    }
}

impl From<model::Stage> for Stage {
    fn from(stage: model::Stage) -> Stage {
        Stage {
            delivery: stage.delivery().into(),
            pool: stage.pool().into(),
            store: stage.store().into(),
        }
    }
}

impl From<model::Delivery> for Delivery {
    fn from(delivery: model::Delivery) -> Delivery {
        Delivery {
            max_attempts: Number::Integer(delivery.max_attempts().get()),
            redelivery: delivery.redelivery().into(),
            ack: delivery.ack().into(),
        }
    }
}

impl From<model::Redelivery> for Redelivery {
    fn from(redelivery: model::Redelivery) -> Redelivery {
        match redelivery {
            model::Redelivery::ClientRetry { timeout } => Redelivery::ClientRetry {
                timeout: timeout.get(),
            },
            model::Redelivery::Visibility { timeout } => Redelivery::Visibility {
                timeout: timeout.get(),
            },
        }
    }
}

impl From<model::AckOrder> for AckOrder {
    fn from(ack: model::AckOrder) -> AckOrder {
        match ack {
            model::AckOrder::AfterEffect { effect_at } => AckOrder::AfterEffect {
                effect_at: effect_at.get(),
            },
            model::AckOrder::BeforeEffect => AckOrder::BeforeEffect,
        }
    }
}

impl From<model::Pool> for Pool {
    fn from(pool: model::Pool) -> Pool {
        Pool {
            replicas: Number::Integer(pool.replicas().get()),
            concurrency: Number::Integer(pool.concurrency().get()),
            service: pool.service().into(),
        }
    }
}

impl From<model::ServiceTime> for ServiceTime {
    fn from(service: model::ServiceTime) -> ServiceTime {
        match service {
            model::ServiceTime::Exponential { mean } => {
                ServiceTime::Exponential { mean: mean.get() }
            }
            model::ServiceTime::Fixed(time) => ServiceTime::Fixed { time: time.get() },
        }
    }
}

impl From<model::Store> for Store {
    fn from(store: model::Store) -> Store {
        Store {
            nodes: store.nodes().into(),
            idempotent_effect: store.idempotent_effect(),
        }
    }
}

impl From<model::StoreNodes> for StoreNodes {
    fn from(nodes: model::StoreNodes) -> StoreNodes {
        match nodes {
            model::StoreNodes::Single => StoreNodes::Single,
            model::StoreNodes::Standby {
                replication,
                failover,
            } => StoreNodes::Standby {
                replication: replication.into(),
                failover: failover.get(),
            },
        }
    }
}

impl From<model::Replication> for Replication {
    fn from(replication: model::Replication) -> Replication {
        match replication {
            model::Replication::Sync => Replication::Sync,
            model::Replication::Async { lag } => Replication::Async { lag: lag.get() },
        }
    }
}

impl From<model::Workload> for Workload {
    fn from(workload: model::Workload) -> Workload {
        match workload {
            model::Workload::Open { normal, peak } => Workload::Open {
                normal: normal.get(),
                peak: peak.get(),
            },
            model::Workload::Backlog { items, start } => Workload::Backlog {
                items: Number::Integer(items.get()),
                start: start.get(),
            },
        }
    }
}

impl From<model::Slo> for Slo {
    fn from(slo: model::Slo) -> Slo {
        match slo {
            model::Slo::Availability { objective, window } => Slo::Availability {
                objective: objective.get(),
                window: window.get(),
            },
            model::Slo::Latency {
                threshold,
                objective,
            } => Slo::Latency {
                threshold: threshold.get(),
                objective: objective.get(),
            },
            model::Slo::Completion { deadline, on_time } => Slo::Completion {
                deadline: deadline.get(),
                on_time: on_time.map(model::Ratio::get),
            },
        }
    }
}

impl From<model::FaultBounds> for FaultBounds {
    fn from(bounds: model::FaultBounds) -> FaultBounds {
        FaultBounds {
            processor_crashes: Number::Integer(bounds.processor_crashes().get()),
            store_failures: Number::Integer(bounds.store_failures().get()),
        }
    }
}

impl From<&model::Scenario> for Scenario {
    fn from(scenario: &model::Scenario) -> Scenario {
        Scenario {
            load: scenario.load().into(),
            faults: scenario.faults().iter().copied().map(Into::into).collect(),
        }
    }
}

impl From<model::Load> for Load {
    fn from(load: model::Load) -> Load {
        match load {
            model::Load::Normal => Load::Normal,
            model::Load::Peak => Load::Peak,
            model::Load::Backlog => Load::Backlog,
        }
    }
}

impl From<model::TimedFault> for TimedFault {
    fn from(timed: model::TimedFault) -> TimedFault {
        TimedFault {
            fault: timed.fault().into(),
            at: timed.at().into(),
        }
    }
}

impl From<model::Fault> for Fault {
    fn from(fault: model::Fault) -> Fault {
        match fault {
            model::Fault::ProcessorCrash => Fault::ProcessorCrash,
            model::Fault::StoreFailure => Fault::StoreFailure,
        }
    }
}

impl From<model::FaultTime> for FaultTime {
    fn from(at: model::FaultTime) -> FaultTime {
        match at {
            model::FaultTime::At(time) => FaultTime::At { time: time.get() },
            model::FaultTime::Sweep { points } => FaultTime::Sweep {
                points: Number::Integer(points.get()),
            },
        }
    }
}

impl From<model::SpecError> for SpecError {
    fn from(error: model::SpecError) -> SpecError {
        SpecError {
            path: error.path.to_string(),
            violation: error.violation.into(),
        }
    }
}

impl From<model::Violation> for Violation {
    fn from(violation: model::Violation) -> Violation {
        match violation {
            model::Violation::Value(expected) => Violation::OutOfRange {
                expected: expected.into(),
            },
            model::Violation::Zero => Violation::Zero,
            model::Violation::PeakBelowNormal => Violation::PeakBelowNormal,
            model::Violation::WorkloadMismatch => Violation::WorkloadMismatch,
            model::Violation::FaultsExceedBounds(fault) => Violation::FaultsExceedBounds {
                fault: fault.into(),
            },
            model::Violation::NoScenario => Violation::NoScenario,
            model::Violation::TooManyScenarios => Violation::TooManyScenarios,
            model::Violation::TooManySweepRuns => Violation::TooManySweepRuns,
            model::Violation::TooMuchWork => Violation::TooMuchWork,
            model::Violation::TooManyFaults => Violation::TooManyFaults,
            model::Violation::TooManySlos => Violation::TooManySlos,
        }
    }
}

impl From<model::OutOfRange> for ValueType {
    fn from(out_of_range: model::OutOfRange) -> ValueType {
        match out_of_range {
            model::OutOfRange::Seconds => ValueType::Seconds,
            model::OutOfRange::Rate => ValueType::Rate,
            model::OutOfRange::Ratio => ValueType::Ratio,
            model::OutOfRange::Count => ValueType::Count,
            model::OutOfRange::Attempts => ValueType::Attempts,
            model::OutOfRange::PerYear => ValueType::PerYear,
        }
    }
}

impl From<check::CheckOutcomes> for CheckOutcomes {
    fn from(outcomes: check::CheckOutcomes) -> CheckOutcomes {
        CheckOutcomes {
            no_duplicate_effect: outcomes.no_duplicate_effect.into(),
            no_lost_acked_work: outcomes.no_lost_acked_work.into(),
            always_completable: outcomes.always_completable.into(),
        }
    }
}

impl From<check::CheckOutcome> for CheckOutcome {
    fn from(outcome: check::CheckOutcome) -> CheckOutcome {
        match outcome {
            check::CheckOutcome::Holds { bounds, states } => CheckOutcome::Holds {
                bounds: bounds.into(),
                states,
            },
            check::CheckOutcome::Violated { bounds, trace } => CheckOutcome::Violated {
                bounds: bounds.into(),
                trace: trace.into_iter().map(Into::into).collect(),
            },
            check::CheckOutcome::LimitReached { bounds, states } => CheckOutcome::LimitReached {
                bounds: bounds.into(),
                states,
            },
        }
    }
}

impl From<kernel::Action> for Action {
    fn from(action: kernel::Action) -> Action {
        match action {
            kernel::Action::Dispatch(item) => Action::Dispatch { item: item.0 },
            kernel::Action::GiveUp(item) => Action::GiveUp { item: item.0 },
            kernel::Action::Start(attempt, processor) => Action::Start {
                attempt: attempt.0,
                processor: processor.0,
            },
            kernel::Action::Effect(attempt) => Action::Effect { attempt: attempt.0 },
            kernel::Action::Ack(attempt) => Action::Ack { attempt: attempt.0 },
            kernel::Action::Crash(processor) => Action::Crash {
                processor: processor.0,
            },
            kernel::Action::Replicate(item) => Action::Replicate { item: item.0 },
            kernel::Action::StoreFail => Action::StoreFail,
            kernel::Action::StoreRecover => Action::StoreRecover,
        }
    }
}

impl From<sim::Simulated> for Simulated {
    fn from(simulated: sim::Simulated) -> Simulated {
        match simulated {
            sim::Simulated::Open {
                observed_seconds,
                counts,
                incident,
            } => Simulated::Open {
                observed_seconds,
                counts: counts.into(),
                incident: incident.map(Into::into),
            },
            sim::Simulated::Backlog {
                counts,
                completion,
                worst_fault_times,
                swept,
            } => Simulated::Backlog {
                counts: counts.into(),
                completion: completion.into(),
                worst_fault_times: worst_fault_times
                    .into_iter()
                    .map(model::Seconds::get)
                    .collect(),
                swept: swept.into_iter().map(Into::into).collect(),
            },
        }
    }
}

impl From<sim::Counts> for Counts {
    fn from(counts: sim::Counts) -> Counts {
        Counts {
            arrivals: counts.arrivals,
            succeeded: counts.succeeded,
            gave_up: counts.gave_up,
            pending: counts.pending,
            duplicates: counts.duplicates,
            lost: counts.lost,
            within: counts.within.into_iter().map(Into::into).collect(),
            live_timeouts: counts.live_timeouts,
        }
    }
}

impl From<sim::Within> for Within {
    fn from(within: sim::Within) -> Within {
        Within {
            threshold: within.threshold.get(),
            succeeded: within.succeeded,
        }
    }
}

impl From<sim::Incident> for Incident {
    fn from(incident: sim::Incident) -> Incident {
        Incident {
            baseline_failures: incident.baseline_failures,
            recovery: incident.recovery.into(),
        }
    }
}

impl From<sim::Recovery> for Recovery {
    fn from(recovery: sim::Recovery) -> Recovery {
        match recovery {
            sim::Recovery::Recovered {
                after,
                extra_failures,
            } => Recovery::Recovered {
                after: after.get(),
                extra_failures,
            },
            sim::Recovery::DoesNotRecover => Recovery::DoesNotRecover,
            sim::Recovery::CutShort => Recovery::CutShort,
            sim::Recovery::FaultNotReached => Recovery::FaultNotReached,
        }
    }
}

impl From<sim::Completion> for Completion {
    fn from(completion: sim::Completion) -> Completion {
        match completion {
            sim::Completion::At(time) => Completion::At { time: time.get() },
            sim::Completion::AfterMaxSeconds => Completion::AfterMaxSeconds,
            sim::Completion::Never => Completion::Never,
        }
    }
}

impl From<&assess::Finding> for Finding {
    fn from(finding: &assess::Finding) -> Finding {
        Finding {
            requirement: finding.requirement.into(),
            verdict: finding.verdict.into(),
            evidence: finding.evidence.iter().map(Into::into).collect(),
            assumptions: finding
                .assumptions
                .iter()
                .copied()
                .map(Into::into)
                .collect(),
        }
    }
}

impl From<assess::Requirement> for Requirement {
    fn from(requirement: assess::Requirement) -> Requirement {
        match requirement {
            assess::Requirement::NoDuplicateEffect => Requirement::NoDuplicateEffect,
            assess::Requirement::NoLostAckedWork => Requirement::NoLostAckedWork,
            assess::Requirement::AlwaysCompletable => Requirement::AlwaysCompletable,
            assess::Requirement::Capacity => Requirement::Capacity,
            assess::Requirement::Slo(slo) => Requirement::Slo { slo: slo.into() },
        }
    }
}

impl From<assess::Verdict> for Verdict {
    fn from(verdict: assess::Verdict) -> Verdict {
        match verdict {
            assess::Verdict::Met => Verdict::Met,
            assess::Verdict::NotMet => Verdict::NotMet,
            assess::Verdict::Undetermined => Verdict::Undetermined,
        }
    }
}

impl From<&assess::Evidence> for Evidence {
    fn from(evidence: &assess::Evidence) -> Evidence {
        match evidence {
            &assess::Evidence::Computed { quantity, value } => Evidence::Computed {
                quantity: quantity.into(),
                value,
            },
            &assess::Evidence::Simulated {
                scenario,
                ref observed,
                verdict,
            } => Evidence::Simulated {
                scenario,
                observed: observed.clone().into(),
                verdict: match verdict {
                    Some(assess::Verdict::Met) => SceneVerdict::Met,
                    Some(assess::Verdict::NotMet) => SceneVerdict::NotMet,
                    Some(assess::Verdict::Undetermined) => SceneVerdict::Undetermined,
                    None => SceneVerdict::NotJudged,
                },
            },
            assess::Evidence::Checked(outcome) => Evidence::Checked {
                outcome: outcome.clone().into(),
            },
            &assess::Evidence::Estimated {
                basis,
                estimate,
                verdict,
            } => Evidence::Estimated {
                basis: match basis {
                    assess::Basis::Load(load) => Basis::Load { load: load.into() },
                    assess::Basis::Mixed { peak_share } => Basis::Mixed { peak_share },
                },
                estimate: match estimate {
                    assess::Estimate::Expected {
                        failures,
                        budget,
                        availability,
                    } => Estimate::Expected {
                        failures,
                        budget,
                        availability,
                    },
                    assess::Estimate::OnTime {
                        on_time,
                        objective,
                        faults,
                    } => Estimate::OnTime {
                        on_time,
                        objective,
                        faults,
                    },
                    assess::Estimate::Unbounded => Estimate::Unbounded,
                    assess::Estimate::Unknown => Estimate::Unknown,
                },
                verdict: verdict.into(),
            },
        }
    }
}

impl From<assess::Quantity> for Quantity {
    fn from(quantity: assess::Quantity) -> Quantity {
        match quantity {
            assess::Quantity::CapacityAfterCrashes => Quantity::CapacityAfterCrashes,
            assess::Quantity::ErrorBudgetSeconds => Quantity::ErrorBudgetSeconds,
            assess::Quantity::ErrorBudgetItems { load } => {
                Quantity::ErrorBudgetItems { load: load.into() }
            }
            assess::Quantity::RecoveryMargin { load } => {
                Quantity::RecoveryMargin { load: load.into() }
            }
        }
    }
}

impl From<assess::Observed> for Observed {
    fn from(observed: assess::Observed) -> Observed {
        match observed {
            assess::Observed::NotMeasured => Observed::NotMeasured,
            assess::Observed::Steady { failed, arrivals } => Observed::Steady { failed, arrivals },
            assess::Observed::Incident(allowance) => Observed::Incident {
                allowance: allowance.into(),
            },
            assess::Observed::Within {
                succeeded,
                arrivals,
            } => Observed::Within {
                succeeded,
                arrivals,
            },
            assess::Observed::Completion {
                completion,
                worst_fault_times,
            } => Observed::Completion {
                completion: completion.into(),
                worst_fault_times: worst_fault_times
                    .into_iter()
                    .map(model::Seconds::get)
                    .collect(),
            },
            assess::Observed::Unsteady(reason) => Observed::Unsteady {
                reason: reason.into(),
            },
            assess::Observed::Duplicates(count) => Observed::Duplicates { count },
            assess::Observed::Lost(count) => Observed::Lost { count },
        }
    }
}

impl From<assess::Unsteady> for Unsteady {
    fn from(reason: assess::Unsteady) -> Unsteady {
        match reason {
            assess::Unsteady::Overloaded { rate, capacity } => {
                Unsteady::Overloaded { rate, capacity }
            }
            assess::Unsteady::TimesOut { share } => Unsteady::TimesOut { share },
            assess::Unsteady::Tips { waits } => Unsteady::Tips { waits },
            assess::Unsteady::Slow { within } => Unsteady::Slow { within },
        }
    }
}

impl From<assess::IncidentAllowance> for IncidentAllowance {
    fn from(allowance: assess::IncidentAllowance) -> IncidentAllowance {
        match allowance {
            assess::IncidentAllowance::BaselineOverBudget { failed, arrivals } => {
                IncidentAllowance::BaselineOverBudget { failed, arrivals }
            }
            assess::IncidentAllowance::DoesNotRecover { observed_seconds } => {
                IncidentAllowance::DoesNotRecover { observed_seconds }
            }
            assess::IncidentAllowance::CutShort { observed_seconds } => {
                IncidentAllowance::CutShort { observed_seconds }
            }
            assess::IncidentAllowance::FaultNotReached { observed_seconds } => {
                IncidentAllowance::FaultNotReached { observed_seconds }
            }
            assess::IncidentAllowance::Unlimited => IncidentAllowance::Unlimited,
            assess::IncidentAllowance::AtMost {
                times,
                lost,
                recovered_after,
            } => IncidentAllowance::AtMost {
                times,
                lost,
                recovered_after: recovered_after.get(),
            },
        }
    }
}

impl From<assess::Assumption> for Assumption {
    fn from(assumption: assess::Assumption) -> Assumption {
        Assumption {
            kind: match assumption.kind {
                assess::AssumptionKind::TimelyTimeouts => AssumptionKind::TimelyTimeouts,
                assess::AssumptionKind::RestoredBetweenIncidents => {
                    AssumptionKind::RestoredBetweenIncidents
                }
            },
            tested: match assumption.tested {
                assess::Tested::NotTested => Tested::NotTested,
                assess::Tested::Held => Tested::Held,
                assess::Tested::Broken { times, scenario } => Tested::Broken { times, scenario },
            },
        }
    }
}
