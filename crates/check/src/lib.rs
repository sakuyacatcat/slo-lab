#![forbid(unsafe_code)]

mod completion;
mod outcome;
mod safety;
mod search;

use std::num::NonZeroU32;

use slo_kernel::{ItemId, Timing};
use slo_model::{FaultBounds, Stage};

pub use outcome::{CheckOutcome, CheckOutcomes, StateLimit};

use crate::search::System;

/// 所見を作るときに調べる Item の数。設計は、1 個で調べると決めている (ADR-0025)。
pub const ITEMS: NonZeroU32 = NonZeroU32::MIN;

/// 3 つの性質を、障害が `bounds` の回数まで起きる範囲で調べる。
///
/// `limit` は、安全性の探索と `AlwaysCompletable` の探索のそれぞれにかかる。
pub fn check(
    stage: &Stage,
    bounds: FaultBounds,
    items: NonZeroU32,
    limit: StateLimit,
) -> CheckOutcomes {
    let items: Vec<_> = (0..items.get()).map(ItemId).collect();
    let system = |timing| System {
        stage,
        bounds,
        items: &items,
        timing,
    };
    let [no_duplicate_effect, no_lost_acked_work] = safety::check(&system(Timing::Spurious), limit);
    CheckOutcomes {
        no_duplicate_effect,
        no_lost_acked_work,
        always_completable: completion::check(&system(Timing::Timely), limit),
    }
}
