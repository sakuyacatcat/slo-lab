use std::mem;

use slo_model::{Replication, StoreNodes};

use crate::action::ItemId;
use crate::per_item::PerItem;

/// Item ごとの effect 数。effect のない Item は 0 である。
type Effects = PerItem<u32>;

/// Store の node の状態。失われた node は戻らない。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum StoreState {
    /// 2 台が、いつも同じ内容を持つ。
    Mirrored(Effects),
    /// 2 台のうち、複製が遅れて追いつく。
    Trailing {
        serving: Effects,
        standby: Effects,
    },
    /// 残った 1 台が応答している。
    Alone(Effects),
    /// 残った 1 台が、まだ応答を始めていない。
    TakingOver(Effects),
    Lost,
}

impl StoreState {
    pub(crate) fn initial(nodes: StoreNodes) -> StoreState {
        match nodes {
            StoreNodes::Single => StoreState::Alone(Effects::default()),
            StoreNodes::Standby {
                replication: Replication::Sync,
                ..
            } => StoreState::Mirrored(Effects::default()),
            StoreNodes::Standby {
                replication: Replication::Async { .. },
                ..
            } => StoreState::Trailing {
                serving: Effects::default(),
                standby: Effects::default(),
            },
        }
    }

    /// 応答中の node の内容。引き継ぎの途中では、引き継ぐ内容。
    pub(crate) fn effects(&self) -> Option<&Effects> {
        match self {
            StoreState::Mirrored(effects)
            | StoreState::Trailing {
                serving: effects, ..
            }
            | StoreState::Alone(effects)
            | StoreState::TakingOver(effects) => Some(effects),
            StoreState::Lost => None,
        }
    }

    pub(crate) fn responding(&self) -> bool {
        !matches!(self, StoreState::TakingOver(_) | StoreState::Lost)
    }

    pub(crate) fn taking_over(&self) -> bool {
        matches!(self, StoreState::TakingOver(_))
    }

    /// 複製が、この Item について遅れているか。
    pub(crate) fn trails(&self, item: ItemId) -> bool {
        matches!(self, StoreState::Trailing { serving, standby }
            if standby.get(item) < serving.get(item))
    }

    pub(crate) fn write(&mut self, item: ItemId, idempotent: bool) {
        if let StoreState::Mirrored(effects)
        | StoreState::Trailing {
            serving: effects, ..
        }
        | StoreState::Alone(effects) = self
        {
            effects.update(item, |count| {
                if *count == 0 || !idempotent {
                    *count += 1;
                }
            });
        }
    }

    pub(crate) fn replicate(&mut self, item: ItemId) {
        if let StoreState::Trailing { serving, standby } = self {
            let count = serving.get(item);
            standby.update(item, |copied| *copied = count);
        }
    }

    pub(crate) fn fail(&mut self) {
        *self = match mem::replace(self, StoreState::Lost) {
            StoreState::Mirrored(effects)
            | StoreState::Trailing {
                standby: effects, ..
            } => StoreState::TakingOver(effects),
            StoreState::Alone(_) | StoreState::TakingOver(_) | StoreState::Lost => StoreState::Lost,
        };
    }

    pub(crate) fn recover(&mut self) {
        if let StoreState::TakingOver(effects) = self {
            *self = StoreState::Alone(mem::take(effects));
        }
    }
}
