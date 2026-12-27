use std::collections::BTreeSet;

use slo_kernel::{ItemId, State, Timing, apply, enabled};
use slo_model::Spec;

/// checker と同じ範囲。Item 1 個で、`Spurious` で到達できる状態のどれかが `broken` か。
pub fn reaches(spec: &Spec, broken: fn(&State) -> bool) -> bool {
    let stage = spec.stage();
    let initial = State::initial(&stage, spec.faults());
    let mut visited = BTreeSet::from([initial.clone()]);
    let mut pending = vec![initial];
    while let Some(state) = pending.pop() {
        if broken(&state) {
            return true;
        }
        for action in enabled(&stage, &state, &[ItemId(0)], Timing::Spurious) {
            let mut next = state.clone();
            apply(&stage, &mut next, action);
            if visited.insert(next.clone()) {
                pending.push(next);
            }
        }
    }
    false
}
