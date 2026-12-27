use slo_model::{Ratio, Scenario, Seconds};
use slo_sim::{Completion, Counts, Simulated};

use crate::finding::{Evidence, Finding, NonEmpty, Observed, Requirement, Verdict};

pub(crate) fn counts(simulated: &Simulated) -> &Counts {
    let (Simulated::Open { counts, .. } | Simulated::Backlog { counts, .. }) = simulated;
    counts
}

/// 場面ごとの観測を、場面の順の根拠と、いちばん悪い判定にまとめる。判定が `None` の場面は、判定に使わない。
///
/// 判定に使う場面が 1 つもなければ、何も測っていないので `Verdict::Undetermined` を返す。
pub(crate) fn scenes(
    observed: impl Iterator<Item = (Observed, Option<Verdict>)>,
) -> (Vec<Evidence>, Verdict) {
    let (evidence, verdicts): (Vec<_>, Vec<_>) = (0..=u32::MAX)
        .zip(observed)
        .map(|(scenario, (observed, verdict))| {
            let evidence = Evidence::Simulated {
                scenario,
                observed,
                verdict,
            };
            (evidence, verdict)
        })
        .unzip();
    let worst = verdicts.into_iter().flatten().max();
    (evidence, worst.unwrap_or(Verdict::Undetermined))
}

fn finding(
    requirement: Requirement,
    observed: impl Iterator<Item = (Observed, Option<Verdict>)>,
) -> Option<Finding> {
    let (evidence, verdict) = scenes(observed);
    Some(Finding {
        requirement,
        verdict,
        evidence: NonEmpty::from_vec(evidence)?,
        assumptions: Vec::new(),
    })
}

/// 到着した全 Item のうち、閾値以内に成功した割合が、障害のないどの場面でも `objective` 以上か。
///
/// 障害のある場面は、割合を見せるだけで、判定に使わない。観測の長さで割合が変わるからである (ADR-0030)。
/// `index` は、`Spec` の `Slo::Latency` の中で何番目かを 0 から数えた値。
pub(crate) fn latency(
    requirement: Requirement,
    objective: Ratio,
    index: usize,
    scenarios: &[Scenario],
    simulated: &[Simulated],
) -> Option<Finding> {
    let observe = |(scenario, run): (&Scenario, _)| {
        let counts = counts(run);
        match counts.within.get(index) {
            Some(within) if counts.arrivals > 0 => {
                let met =
                    f64::from(within.succeeded) >= objective.get() * f64::from(counts.arrivals);
                let verdict = if met { Verdict::Met } else { Verdict::NotMet };
                (
                    Observed::Within {
                        succeeded: within.succeeded,
                        arrivals: counts.arrivals,
                    },
                    scenario.faults().is_empty().then_some(verdict),
                )
            }
            _ => (Observed::NotMeasured, Some(Verdict::Undetermined)),
        }
    };
    finding(requirement, scenarios.iter().zip(simulated).map(observe))
}

/// どの場面でも、全 Item が成功して `deadline` までに終わるか。
pub(crate) fn completion(
    requirement: Requirement,
    deadline: Seconds,
    simulated: &[Simulated],
) -> Option<Finding> {
    let observe = |run: &Simulated| match run {
        Simulated::Backlog {
            completion,
            worst_fault_times,
            ..
        } => {
            let met = matches!(completion, Completion::At(at) if at.get() <= deadline.get());
            let verdict = if met { Verdict::Met } else { Verdict::NotMet };
            let observed = Observed::Completion {
                completion: *completion,
                worst_fault_times: worst_fault_times.clone(),
            };
            (observed, Some(verdict))
        }
        // 到着が続く実行に、終わる時刻はない。
        Simulated::Open { .. } => (Observed::NotMeasured, Some(Verdict::Undetermined)),
    };
    finding(requirement, simulated.iter().map(observe))
}
