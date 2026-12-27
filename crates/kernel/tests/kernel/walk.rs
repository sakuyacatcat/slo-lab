//! `guard` が通る手だけを無作為に並べる。候補は `enabled` に頼らず、すべての手から選ぶ。

use proptest::prelude::*;
use proptest::sample::Index;
use proptest::test_runner::{Config, RngSeed};
use slo_kernel::{Action, AttemptId, ItemId, Phase, ProcId, Timing};

use crate::run::{Ack, Nodes, Run, Setup};

pub const ITEMS: [ItemId; 2] = [ItemId(0), ItemId(1)];

/// 環境変数 `PROPTEST_RNG_SEED` と `PROPTEST_CASES` は、この設定より優先される。
pub fn config() -> Config {
    Config {
        rng_seed: RngSeed::Fixed(20_261_225),
        failure_persistence: None,
        ..Config::default()
    }
}

pub fn setups() -> impl Strategy<Value = Setup> {
    (
        1..=3_u32,
        1..=3_u32,
        0..=3_u32,
        0..=2_u32,
        prop_oneof![Just(Nodes::Single), Just(Nodes::Sync), Just(Nodes::Async)],
        any::<bool>(),
        prop_oneof![Just(Ack::AfterEffect), Just(Ack::BeforeEffect)],
    )
        .prop_map(
            |(max_attempts, replicas, crashes, store_failures, nodes, idempotent, ack)| Setup {
                max_attempts,
                replicas,
                crashes,
                store_failures,
                nodes,
                idempotent,
                ack,
            },
        )
}

pub fn timings() -> impl Strategy<Value = Timing> {
    prop_oneof![Just(Timing::Spurious), Just(Timing::Timely)]
}

pub fn picks() -> impl Strategy<Value = Vec<Index>> {
    prop::collection::vec(any::<Index>(), 0..60)
}

/// 初期状態から通る手を選んで進めた、手と、その直後の状態の列。通る手がなくなったら止まる。
pub fn walk(setup: Setup, timing: Timing, picks: &[Index]) -> Vec<(Action, Run)> {
    let actions = every_action(setup);
    let mut run = Run::new(setup);
    let mut trace = Vec::new();
    for pick in picks {
        let allowed: Vec<_> = actions
            .iter()
            .copied()
            .filter(|&action| run.allows(action, timing))
            .collect();
        if allowed.is_empty() {
            break;
        }
        let action = *pick.get(&allowed);
        run.step(action, timing);
        trace.push((action, run.clone()));
    }
    trace
}

/// この構成で書けるすべての手。いない処理役と、届けない番号の attempt を 1 つずつ含む。
pub fn every_action(setup: Setup) -> Vec<Action> {
    let procs = || (0..=setup.replicas).map(ProcId);
    let mut actions = vec![Action::StoreFail, Action::StoreRecover];
    for item in ITEMS {
        actions.extend([
            Action::Dispatch(item),
            Action::GiveUp(item),
            Action::Replicate(item),
        ]);
    }
    for id in attempt_ids(setup) {
        actions.extend([Action::Effect(id), Action::Ack(id)]);
        actions.extend(procs().map(|proc| Action::Start(id, proc)));
    }
    actions.extend(procs().map(Action::Crash));
    actions
}

pub fn attempt_ids(setup: Setup) -> impl Iterator<Item = AttemptId> {
    (0..=2 * setup.max_attempts).map(AttemptId)
}

pub fn phase_proc(phase: Phase) -> Option<ProcId> {
    match phase {
        Phase::Waiting => None,
        Phase::Started(proc) | Phase::Effected(proc) | Phase::Acked(proc) => Some(proc),
    }
}
