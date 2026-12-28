use slo_model::{AckOrder, Stage};

use crate::action::{Action, AttemptId, ItemId, ProcId};
use crate::state::{Outcome, Phase, State};

/// timeout がいつ起きうるか。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timing {
    /// attempt が生きていても起きうる。
    Spurious,
    /// その Item の attempt がすべて消えたときだけ起きる。
    Timely,
}

/// この状態で、この手が起きうるか。
pub fn guard(stage: &Stage, state: &State, action: Action, timing: Timing) -> bool {
    match action {
        Action::Dispatch(item) => {
            !used_up(stage, state, item) && dispatcher_acts(state, item, timing)
        }
        Action::GiveUp(item) => used_up(stage, state, item) && dispatcher_acts(state, item, timing),
        Action::Start(id, proc) => {
            phase(state, id) == Some(Phase::Waiting) && is_up(stage, state, proc)
        }
        Action::Effect(id) => {
            state.store.responding()
                && matches!(
                    (phase(state, id), stage.delivery().ack()),
                    (Some(Phase::Started(_)), AckOrder::AfterEffect { .. })
                        | (Some(Phase::Acked(_)), AckOrder::BeforeEffect)
                )
        }
        Action::Ack(id) => matches!(
            (phase(state, id), stage.delivery().ack()),
            (Some(Phase::Effected(_)), AckOrder::AfterEffect { .. })
                | (Some(Phase::Started(_)), AckOrder::BeforeEffect)
        ),
        Action::Crash(proc) => state.crashes_left > 0 && is_up(stage, state, proc),
        Action::Replicate(item) => state.store.trails(item),
        Action::StoreFail => state.store_failures_left > 0 && state.store.responding(),
        Action::StoreRecover => state.store.taking_over(),
    }
}

fn used_up(stage: &Stage, state: &State, item: ItemId) -> bool {
    state.attempts(item) >= stage.delivery().max_attempts().get()
}

/// 届けた側が、この Item について次の手を打ちうるか。
fn dispatcher_acts(state: &State, item: ItemId, timing: Timing) -> bool {
    state.outcome(item).is_none()
        && match timing {
            Timing::Spurious => true,
            Timing::Timely => state.live.iter().all(|(_, attempt)| attempt.item != item),
        }
}

fn is_up(stage: &Stage, state: &State, proc: ProcId) -> bool {
    proc.0 < stage.pool().replicas().get() && !state.crashed.contains(&proc)
}

fn phase(state: &State, id: AttemptId) -> Option<Phase> {
    state.attempt(id).map(|attempt| attempt.phase)
}

/// 1 手を適用する。`guard` が通る手だけを渡す。
///
/// 通らない手を渡しても panic はしないが、できた状態に意味はない。
pub fn apply(stage: &Stage, state: &mut State, action: Action) {
    match action {
        Action::Dispatch(item) => {
            state.items.update(item, |item| item.attempts += 1);
            state.live.add(item);
        }
        Action::GiveUp(item) => state.decide(item, Outcome::GaveUp),
        Action::Start(id, proc) => state.live.start(id, proc),
        Action::Effect(id) => {
            if let Some(item) = state.live.finish(id, Phase::Effected) {
                state.store.write(item, stage.store().idempotent_effect());
            }
        }
        Action::Ack(id) => {
            if let Some(item) = state.live.finish(id, Phase::Acked) {
                state.decide(item, Outcome::Succeeded);
            }
        }
        Action::Crash(proc) => {
            state.crashes_left = state.crashes_left.saturating_sub(1);
            state.crashed.insert(proc);
            state.live.crash(proc);
        }
        Action::Replicate(item) => state.store.replicate(item),
        Action::StoreFail => {
            state.store_failures_left = state.store_failures_left.saturating_sub(1);
            state.store.fail();
        }
        Action::StoreRecover => state.store.recover(),
    }
}

/// `guard` が通る手を、いつも同じ順で並べる。`items` は、この実行で扱うすべての Item。
pub fn enabled(stage: &Stage, state: &State, items: &[ItemId], timing: Timing) -> Vec<Action> {
    let procs: Vec<_> = (0..stage.pool().replicas().get()).map(ProcId).collect();
    enabled_among(stage, state, items, timing, &procs)
}

/// `enabled` の手のうち、処理役の番号の付け替えで移り合う手から、1 つずつを選んで並べる。順は `enabled` と同じ。
///
/// attempt を持たず、止まってもいない処理役は、どれも同じ働きをする。その中からは、番号のいちばん小さい 1 台だけを使う。
/// 並べる手の数は、処理役の台数によらない。
pub fn representatives(
    stage: &Stage,
    state: &State,
    items: &[ItemId],
    timing: Timing,
) -> Vec<Action> {
    let mut procs = state.busy();
    let idle = (0..stage.pool().replicas().get())
        .map(ProcId)
        .find(|proc| !procs.contains(proc) && !state.crashed.contains(proc));
    procs.extend(idle);
    let procs: Vec<_> = procs.into_iter().collect();
    enabled_among(stage, state, items, timing, &procs)
}

/// `procs` の処理役だけを使う手のうち、`guard` が通る手。`procs` は番号の小さい順に渡す。
fn enabled_among(
    stage: &Stage,
    state: &State,
    items: &[ItemId],
    timing: Timing,
    procs: &[ProcId],
) -> Vec<Action> {
    let procs = || procs.iter().copied();
    let mut actions = Vec::new();
    for &item in items {
        actions.extend([
            Action::Dispatch(item),
            Action::GiveUp(item),
            Action::Replicate(item),
        ]);
    }
    for (id, _) in state.live.iter() {
        actions.extend(procs().map(|proc| Action::Start(id, proc)));
        actions.extend([Action::Effect(id), Action::Ack(id)]);
    }
    actions.extend(procs().map(Action::Crash));
    actions.extend([Action::StoreFail, Action::StoreRecover]);
    actions.retain(|&action| guard(stage, state, action, timing));
    actions
}
