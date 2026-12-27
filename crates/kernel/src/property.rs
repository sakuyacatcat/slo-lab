use std::collections::BTreeSet;

use crate::action::ItemId;
use crate::state::{Outcome, Phase, State};

/// `NoDuplicateEffect`。どの Item も、応答中の node の effect 数が 1 以下。
pub fn no_duplicate_effect(state: &State) -> bool {
    state
        .store
        .effects()
        .is_none_or(|effects| effects.values().all(|&count| count <= 1))
}

/// `NoLostAckedWork`。結末が成功の Item はどれも、応答中の node に effect が残っているか、
/// まだ effect していない生きた attempt を持つ。
pub fn no_lost_acked_work(state: &State) -> bool {
    let effect_to_come: BTreeSet<_> = state
        .live
        .iter()
        .filter(|(_, attempt)| !matches!(attempt.phase, Phase::Effected(_)))
        .map(|(_, attempt)| attempt.item)
        .collect();
    state
        .items
        .iter()
        .filter(|(_, item)| item.outcome == Some(Outcome::Succeeded))
        .all(|(&item, _)| state.effects(item) > 0 || effect_to_come.contains(&item))
}

/// すべての Item が成功し、effect が残っている。`AlwaysCompletable` が行き先にする状態。
pub fn all_done(state: &State, items: &[ItemId]) -> bool {
    items
        .iter()
        .all(|&item| state.outcome(item) == Some(Outcome::Succeeded) && state.effects(item) > 0)
}
