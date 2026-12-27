#![forbid(unsafe_code)]

mod agenda;
mod backlog;
mod draws;
mod driver;
mod limit;
mod open;
mod outcome;
mod slots;

use slo_model::{Spec, Workload};

pub use limit::RunLimit;
pub use outcome::{Completion, Counts, Incident, Recovery, Simulated, Within};

/// `spec` の場面をすべて走らせ、`scenarios` と同じ順に結果を返す。
///
/// 同じ入力と seed からは、いつも同じ結果が出る。`limit` は `Workload::Open` にだけ効く。
pub fn simulate(spec: &Spec, seed: u32, limit: RunLimit) -> Vec<Simulated> {
    match spec.workload() {
        Workload::Open { normal, peak } => open::simulate(spec, normal, peak, seed, limit),
        Workload::Backlog { items, start } => spec
            .scenarios()
            .iter()
            .map(|scenario| backlog::simulate(spec, items, start, scenario.faults(), seed))
            .collect(),
    }
}
