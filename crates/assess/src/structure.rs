use slo_check::{CheckOutcome, CheckOutcomes};
use slo_sim::Simulated;

use crate::finding::{
    Assumption, AssumptionKind, Evidence, Finding, NonEmpty, Requirement, Tested, Verdict,
};
use crate::measured::counts;

/// 検査器が調べる 3 つの性質の所見。
pub(crate) fn findings(checked: &CheckOutcomes, simulated: &[Simulated]) -> [Finding; 3] {
    [
        finding(
            Requirement::NoDuplicateEffect,
            &checked.no_duplicate_effect,
            Vec::new(),
        ),
        finding(
            Requirement::NoLostAckedWork,
            &checked.no_lost_acked_work,
            Vec::new(),
        ),
        finding(
            Requirement::AlwaysCompletable,
            &checked.always_completable,
            timely_timeouts(simulated),
        ),
    ]
}

fn finding(
    requirement: Requirement,
    outcome: &CheckOutcome,
    assumptions: Vec<Assumption>,
) -> Finding {
    Finding {
        requirement,
        verdict: match outcome {
            CheckOutcome::Holds { .. } => Verdict::Met,
            CheckOutcome::Violated { .. } => Verdict::NotMet,
            // 調べ残した状態がある (ADR-0022)。
            CheckOutcome::LimitReached { .. } => Verdict::Undetermined,
        },
        evidence: NonEmpty::new(Evidence::Checked(outcome.clone()), Vec::new()),
        assumptions,
    }
}

/// 生きている attempt に timeout が起きた場面を並べる。なければ、破れなかったことを 1 つで言う。
fn timely_timeouts(simulated: &[Simulated]) -> Vec<Assumption> {
    let assumption = |tested| Assumption {
        kind: AssumptionKind::TimelyTimeouts,
        tested,
    };
    let broken: Vec<_> = (0..=u32::MAX)
        .zip(simulated)
        .map(|(scenario, run)| (scenario, counts(run).live_timeouts))
        .filter(|&(_, times)| times > 0)
        .map(|(scenario, times)| assumption(Tested::Broken { times, scenario }))
        .collect();
    if !broken.is_empty() {
        broken
    } else if simulated.is_empty() {
        vec![assumption(Tested::NotTested)]
    } else {
        vec![assumption(Tested::Held)]
    }
}
