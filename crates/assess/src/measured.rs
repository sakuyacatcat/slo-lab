use slo_model::{Ratio, Seconds};
use slo_sim::{Completion, Counts, Simulated};

use crate::finding::{Evidence, Finding, NonEmpty, Observed, Requirement, Verdict};

pub(crate) fn counts(simulated: &Simulated) -> &Counts {
    let (Simulated::Open { counts, .. } | Simulated::Backlog { counts, .. }) = simulated;
    counts
}

/// 場面ごとの観測を、場面の順の根拠と、いちばん悪い判定にまとめる。
///
/// 場面が 1 つもなければ、何も測っていないので `Verdict::Undetermined` を返す。
pub(crate) fn scenes(
    observed: impl Iterator<Item = (Observed, Verdict)>,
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
    let worst = verdicts.into_iter().max();
    (evidence, worst.unwrap_or(Verdict::Undetermined))
}

fn finding(
    requirement: Requirement,
    observed: impl Iterator<Item = (Observed, Verdict)>,
) -> Option<Finding> {
    let (evidence, verdict) = scenes(observed);
    Some(Finding {
        requirement,
        verdict,
        evidence: NonEmpty::from_vec(evidence)?,
        assumptions: Vec::new(),
    })
}

/// 到着した全 Item のうち、閾値以内に成功した割合が、どの場面でも `objective` 以上か。
///
/// `index` は、`Spec` の `Slo::Latency` の中で何番目かを 0 から数えた値。
pub(crate) fn latency(
    requirement: Requirement,
    objective: Ratio,
    index: usize,
    simulated: &[Simulated],
) -> Option<Finding> {
    let observe = |run| {
        let counts = counts(run);
        match counts.within.get(index) {
            Some(within) if counts.arrivals > 0 => {
                let met =
                    f64::from(within.succeeded) >= objective.get() * f64::from(counts.arrivals);
                (
                    Observed::Within {
                        succeeded: within.succeeded,
                        arrivals: counts.arrivals,
                    },
                    if met { Verdict::Met } else { Verdict::NotMet },
                )
            }
            _ => (Observed::NotMeasured, Verdict::Undetermined),
        }
    };
    finding(requirement, simulated.iter().map(observe))
}

/// どの場面でも、全 Item が成功して `deadline` までに終わるか。
pub(crate) fn completion(
    requirement: Requirement,
    deadline: Seconds,
    simulated: &[Simulated],
) -> Option<Finding> {
    let observe = |run: &Simulated| match *run {
        Simulated::Backlog { completion, .. } => {
            let met = matches!(completion, Completion::At(at) if at.get() <= deadline.get());
            (
                Observed::Completion(completion),
                if met { Verdict::Met } else { Verdict::NotMet },
            )
        }
        // 到着が続く実行に、終わる時刻はない。
        Simulated::Open { .. } => (Observed::NotMeasured, Verdict::Undetermined),
    };
    finding(requirement, simulated.iter().map(observe))
}
