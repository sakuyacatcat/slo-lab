use slo_kernel::{State, no_duplicate_effect, no_lost_acked_work};

use crate::outcome::{CheckOutcome, StateLimit};
use crate::search::{Search, System};

const PROPERTIES: [fn(&State) -> bool; 2] = [no_duplicate_effect, no_lost_acked_work];

/// `PROPERTIES` のそれぞれが、到達できるどの状態でも成り立つかを調べる。
pub(crate) fn check(system: &System, limit: StateLimit) -> [CheckOutcome; 2] {
    let mut search = Search::new(system, limit);
    let mut traces = [None, None];
    while traces.contains(&None)
        && let Some(node) = search.pop()
    {
        for (trace, holds) in traces.iter_mut().zip(PROPERTIES) {
            if trace.is_none() && !holds(&node.state) {
                *trace = Some(node.trace());
            }
        }
        search.expand(&node);
    }
    traces.map(|trace| {
        trace.map_or_else(
            || search.unviolated(),
            |trace| CheckOutcome::Violated {
                bounds: system.bounds,
                trace,
            },
        )
    })
}
