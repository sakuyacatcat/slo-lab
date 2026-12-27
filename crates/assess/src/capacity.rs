use slo_model::{Pool, Rate, ServiceTime, Spec};

use crate::finding::{Evidence, Finding, NonEmpty, Quantity, Requirement, Verdict};

/// 処理役が `crashed` 台止まったあとに、1 秒に処理できる件数。
pub(crate) fn per_second(pool: Pool, crashed: u32) -> f64 {
    let (ServiceTime::Exponential { mean } | ServiceTime::Fixed(mean)) = pool.service();
    let running = pool.replicas().get().saturating_sub(crashed);
    let slots = f64::from(running) * f64::from(pool.concurrency().get());
    // 処理時間が 0 に近いと、割った結果が無限大になる。
    (slots / mean.get()).min(f64::MAX)
}

pub(crate) fn finding(spec: &Spec, peak: Rate) -> Finding {
    let crashes = spec.faults().processor_crashes().get();
    let value = per_second(spec.stage().pool(), crashes);
    let quantity = Quantity::CapacityAfterCrashes;
    Finding {
        requirement: Requirement::Capacity,
        verdict: if value >= peak.get() {
            Verdict::Met
        } else {
            Verdict::NotMet
        },
        evidence: NonEmpty::new(Evidence::Computed { quantity, value }, Vec::new()),
        assumptions: Vec::new(),
    }
}
