use std::num::NonZeroU32;

use slo_check::{CheckOutcome, CheckOutcomes, StateLimit, check};
use slo_kernel::ItemId;

use crate::setup::Setup;

/// どの構成の状態の数より大きい上限。checker が壊れて状態が増え続けるときに、テストを終わらせる。
pub const AMPLE: StateLimit = StateLimit(100_000);

pub const ONE: &[ItemId] = &[ItemId(0)];
pub const TWO: &[ItemId] = &[ItemId(0), ItemId(1)];

/// 判定と、反例の手数か訪れた状態の数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Holds(u32),
    Violated(usize),
    LimitReached(u32),
}

pub fn outcomes(setup: Setup, items: &[ItemId], limit: StateLimit) -> CheckOutcomes {
    let (stage, faults) = setup.validated();
    let items = u32::try_from(items.len()).ok().and_then(NonZeroU32::new);
    check(&stage, faults, items.expect("1 個以上"), limit)
}

/// `NoDuplicateEffect`、`NoLostAckedWork`、`AlwaysCompletable` の順。
pub fn verdicts(setup: Setup, items: &[ItemId], limit: StateLimit) -> [Verdict; 3] {
    let outcomes = outcomes(setup, items, limit);
    [
        outcomes.no_duplicate_effect,
        outcomes.no_lost_acked_work,
        outcomes.always_completable,
    ]
    .map(|outcome| match outcome {
        CheckOutcome::Holds { states, .. } => Verdict::Holds(states),
        CheckOutcome::Violated { trace, .. } => Verdict::Violated(trace.len()),
        CheckOutcome::LimitReached { states, .. } => Verdict::LimitReached(states),
    })
}
