use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use slo_kernel::ProcId;
use slo_model::Pool;

/// 動いている処理役の、空いている枠。kernel は `concurrency` を読まないので、simulator が数える。
pub(crate) struct Slots {
    free: BTreeMap<ProcId, u32>,
    /// `free` を、枠の多い順、番号の小さい順に並べたもの。空きのない処理役は載せない。
    order: BTreeSet<(Reverse<u32>, ProcId)>,
}

impl Slots {
    pub(crate) fn all_free(pool: Pool) -> Slots {
        let procs = || (0..pool.replicas().get()).map(ProcId);
        let free = pool.concurrency().get();
        Slots {
            free: procs().map(|proc| (proc, free)).collect(),
            order: procs().map(|proc| (Reverse(free), proc)).collect(),
        }
    }

    /// 枠がいちばん多く空いている処理役。
    pub(crate) fn emptiest(&self) -> Option<ProcId> {
        self.order.first().map(|&(_, proc)| proc)
    }

    pub(crate) fn occupy(&mut self, proc: ProcId) {
        self.change(proc, |free| free - 1);
    }

    pub(crate) fn release(&mut self, proc: ProcId) {
        self.change(proc, |free| free + 1);
    }

    pub(crate) fn remove(&mut self, proc: ProcId) {
        if let Some(free) = self.free.remove(&proc) {
            self.order.remove(&(Reverse(free), proc));
        }
    }

    fn change(&mut self, proc: ProcId, next: fn(u32) -> u32) {
        if let Some(free) = self.free.get_mut(&proc) {
            self.order.remove(&(Reverse(*free), proc));
            *free = next(*free);
            if *free > 0 {
                self.order.insert((Reverse(*free), proc));
            }
        }
    }
}
