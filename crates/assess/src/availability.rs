use slo_model::{Load, Ratio, Seconds, Spec, Workload};
use slo_sim::{Incident, Recovery, Simulated};

use crate::capacity;
use crate::finding::{
    Assumption, AssumptionKind, Evidence, Finding, IncidentAllowance, NonEmpty, Observed, Quantity,
    Requirement, Tested, Verdict,
};
use crate::measured::scenes;

/// エラーバジェット。失敗してよい割合と、SLO の期間に到着する件数。
#[derive(Clone, Copy)]
struct Budget {
    ratio: f64,
    arrivals_in_window: f64,
}

impl Budget {
    fn items(self) -> f64 {
        self.arrivals_in_window * self.ratio
    }

    /// `arrivals` 件のうち `failed` 件が失敗する割合は、予算を超えるか。
    fn exceeded_by(self, failed: u32, arrivals: u32) -> bool {
        f64::from(failed) > self.ratio * f64::from(arrivals)
    }
}

/// 場面ごとに、失敗がエラーバジェットに収まるか、障害を何回まで許容できるかを答える。
pub(crate) fn finding(
    spec: &Spec,
    requirement: Requirement,
    objective: Ratio,
    window: Seconds,
    simulated: &[Simulated],
) -> Finding {
    let ratio = 1.0 - objective.get();
    let computed = |quantity, value| Evidence::Computed { quantity, value };
    let budget_seconds = computed(Quantity::ErrorBudgetSeconds, window.get() * ratio);
    // 到着が続かない workload に `Slo::Availability` は書けない (ADR-0023)。
    let Workload::Open { normal, peak } = spec.workload() else {
        return Finding {
            requirement,
            verdict: Verdict::Undetermined,
            evidence: NonEmpty::new(budget_seconds, Vec::new()),
            assumptions: Vec::new(),
        };
    };
    let budget = |load| {
        let rate = if load == Load::Peak { peak } else { normal };
        Budget {
            ratio,
            arrivals_in_window: rate.get() * window.get(),
        }
    };

    let healthy = capacity::per_second(spec.stage().pool(), 0);
    let attempts = f64::from(spec.stage().delivery().max_attempts().get());
    let mut evidence = Vec::new();
    for (load, rate) in [(Load::Normal, normal), (Load::Peak, peak)] {
        evidence.extend([
            computed(Quantity::ErrorBudgetItems { load }, budget(load).items()),
            computed(
                Quantity::RecoveryMargin { load },
                healthy - attempts * rate.get(),
            ),
        ]);
    }

    let (observed, verdict) = scenes(
        spec.scenarios()
            .iter()
            .zip(simulated)
            .map(|(scenario, run)| observe(run, budget(scenario.load())))
            .map(|(observed, verdict)| (observed, Some(verdict))),
    );
    let at_most = observed.iter().any(|evidence| {
        matches!(
            evidence,
            Evidence::Simulated {
                observed: Observed::Incident(IncidentAllowance::AtMost { .. }),
                ..
            }
        )
    });
    evidence.extend(observed);
    Finding {
        requirement,
        verdict,
        evidence: NonEmpty::new(budget_seconds, evidence),
        assumptions: if at_most {
            vec![Assumption {
                kind: AssumptionKind::RestoredBetweenIncidents,
                tested: Tested::NotTested,
            }]
        } else {
            Vec::new()
        },
    }
}

fn observe(run: &Simulated, budget: Budget) -> (Observed, Verdict) {
    let &Simulated::Open {
        observed_seconds,
        ref counts,
        incident,
    } = run
    else {
        return (Observed::NotMeasured, Verdict::Undetermined);
    };
    let arrivals = counts.arrivals;
    if arrivals == 0 {
        return (Observed::NotMeasured, Verdict::Undetermined);
    }
    let within_budget = |exceeded| {
        if exceeded {
            Verdict::NotMet
        } else {
            Verdict::Met
        }
    };
    match incident {
        None => {
            let failed = arrivals.saturating_sub(counts.succeeded);
            (
                Observed::Steady { failed, arrivals },
                within_budget(budget.exceeded_by(failed, arrivals)),
            )
        }
        Some(incident) => {
            let allowance = allowance(incident, arrivals, observed_seconds, budget);
            let verdict = match allowance {
                IncidentAllowance::BaselineOverBudget { .. }
                | IncidentAllowance::DoesNotRecover { .. } => Verdict::NotMet,
                IncidentAllowance::FaultNotReached { .. } | IncidentAllowance::CutShort { .. } => {
                    Verdict::Undetermined
                }
                IncidentAllowance::Unlimited => Verdict::Met,
                IncidentAllowance::AtMost { times, .. } => within_budget(times == 0),
            };
            (Observed::Incident(allowance), verdict)
        }
    }
}

/// 障害なしの実行が予算を超えていれば、回復したかどうかは読まない。
/// 両方が同じだけ失敗し続けていても、シミュレーターは回復と答えるからである (ADR-0026)。
fn allowance(
    incident: Incident,
    arrivals: u32,
    observed_seconds: u32,
    budget: Budget,
) -> IncidentAllowance {
    let failed = incident.baseline_failures;
    if budget.exceeded_by(failed, arrivals) {
        return IncidentAllowance::BaselineOverBudget { failed, arrivals };
    }
    match incident.recovery {
        Recovery::FaultNotReached => IncidentAllowance::FaultNotReached { observed_seconds },
        Recovery::DoesNotRecover => IncidentAllowance::DoesNotRecover { observed_seconds },
        Recovery::CutShort => IncidentAllowance::CutShort { observed_seconds },
        Recovery::Recovered {
            extra_failures: 0, ..
        } => IncidentAllowance::Unlimited,
        Recovery::Recovered {
            after,
            extra_failures,
        } => {
            // 障害がなくても失敗する分は、期間を通して予算を使い続ける。
            let baseline = budget.arrivals_in_window * f64::from(failed) / f64::from(arrivals);
            IncidentAllowance::AtMost {
                times: floor((budget.items() - baseline) / f64::from(extra_failures)),
                lost: extra_failures,
                recovered_after: after,
            }
        }
    }
}

/// `number` 以下で最大の `u32`。負の数は 0 に、`u32` を超える数は `u32::MAX` にする。
fn floor(number: f64) -> u32 {
    // `f64` を `u32` に直す手段は `as` しかない。上の桁から決める。
    (0..u32::BITS).rev().fold(0, |floor, bit| {
        let next = floor + (1 << bit);
        if f64::from(next) <= number {
            next
        } else {
            floor
        }
    })
}
