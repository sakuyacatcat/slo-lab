#![forbid(unsafe_code)]

mod availability;
mod capacity;
mod finding;
mod measured;
mod steady;
mod structure;

use slo_check::{CheckOutcomes, StateLimit};
use slo_model::{Slo, Spec, Workload};
use slo_sim::{RunLimit, Simulated};

pub use finding::{
    Assumption, AssumptionKind, Basis, Estimate, Evidence, Finding, IncidentAllowance, NonEmpty,
    Observed, Quantity, Requirement, Tested, Unsteady, Verdict,
};

/// 検査器とシミュレーターを止める上限。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub states: StateLimit,
    pub run: RunLimit,
}

impl Limits {
    /// `spec` を、ブラウザの中で調べて走らせる上限 (ADR-0038)。
    ///
    /// シミュレーターの仕事量は、届ける回数で増える。検査器の上限は、構成によらない (ADR-0045)。
    pub fn browser(spec: &Spec) -> Limits {
        let stage = spec.stage();
        Limits {
            states: StateLimit::browser(),
            run: RunLimit::browser(stage.delivery().max_attempts()),
        }
    }
}

/// `spec` を検査器とシミュレーターにかけ、要求ごとの所見を返す。
///
/// 同じ入力と seed からは、いつも同じ所見が出る。シミュレーターは、この 1 つの seed でだけ走らせる。
pub fn assess(spec: &Spec, seed: u32, limits: Limits) -> Vec<Finding> {
    let checked = slo_check::check(
        &spec.stage(),
        spec.faults(),
        slo_check::ITEMS,
        limits.states,
    );
    findings(spec, &checked, &slo_sim::simulate(spec, seed, limits.run))
}

/// 検査器とシミュレーターの結果から所見を作る。`simulated` は `spec.scenarios()` と同じ順に並べる。
///
/// 並びは、3 つの性質、処理能力、`spec.slos()` の順。場面のない `Slo::Latency` と `Slo::Completion` には
/// 根拠がないので、所見も作らない。`Slo::Latency` は、障害のない場面だけで判定する。
pub fn findings(spec: &Spec, checked: &CheckOutcomes, simulated: &[Simulated]) -> Vec<Finding> {
    let mut findings = structure::findings(checked, simulated).to_vec();
    if let Workload::Open { peak, .. } = spec.workload() {
        findings.push(capacity::finding(spec, peak));
    }
    // `Counts::within` は、`Slo::Latency` ごとに 1 つ、`Spec` に書いた順に並ぶ。
    let mut latency_slos = 0;
    for &slo in spec.slos() {
        let requirement = Requirement::Slo(slo);
        findings.extend(match slo {
            Slo::Availability { objective, window } => Some(availability::finding(
                spec,
                requirement,
                objective,
                window,
                simulated,
            )),
            Slo::Latency {
                threshold,
                objective,
            } => {
                let index = latency_slos;
                latency_slos += 1;
                measured::latency(spec, requirement, threshold, objective, index, simulated)
            }
            Slo::Completion { deadline, on_time } => {
                measured::completion(spec, requirement, deadline, on_time, simulated)
            }
        });
    }
    findings
}
