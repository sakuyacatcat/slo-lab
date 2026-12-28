use std::cell::LazyCell;
use std::collections::BTreeSet;

use crate::action::ItemId;
use crate::state::{Outcome, Phase, State};

/// `NoDuplicateEffect`。どの Item も、応答中の node の effect 数が 1 以下。
pub fn no_duplicate_effect(state: &State) -> bool {
    state
        .store
        .effects()
        .is_none_or(|effects| effects.iter().all(|(_, count)| count <= 1))
}

/// 失われた Item。結末が成功なのに、応答中の node に effect がなく、まだ effect していない生きた attempt もない。
pub fn lost_acked_work(state: &State) -> impl Iterator<Item = ItemId> {
    let effect_to_come = LazyCell::new(|| -> BTreeSet<_> {
        state
            .live
            .iter()
            .filter(|(_, attempt)| !matches!(attempt.phase, Phase::Effected(_)))
            .map(|(_, attempt)| attempt.item)
            .collect()
    });
    state
        .items
        .iter()
        .filter(|(_, item)| item.outcome == Some(Outcome::Succeeded))
        .map(|(item, _)| item)
        .filter(move |item| state.effects(*item) == 0 && !effect_to_come.contains(item))
}

/// `NoLostAckedWork`。失われた Item がない。
pub fn no_lost_acked_work(state: &State) -> bool {
    lost_acked_work(state).next().is_none()
}

/// すべての Item が成功し、effect が残っている。`AlwaysCompletable` が行き先にする状態。
pub fn all_done(state: &State, items: &[ItemId]) -> bool {
    items
        .iter()
        .all(|&item| state.outcome(item) == Some(Outcome::Succeeded) && state.effects(item) > 0)
}
