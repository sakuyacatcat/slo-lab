use std::collections::VecDeque;
use std::mem;

use slo_kernel::{
    Action, AttemptId, ItemId, Outcome, ProcId, State, Timing, apply, guard, lost_acked_work,
};
use slo_model::{
    AckOrder, Attempts, Count, Fault, Rate, Redelivery, Replication, Seconds, Slo, Spec, Stage,
    StoreNodes,
};

use crate::agenda::{Agenda, Next};
use crate::draws::Draws;
use crate::outcome::{Counts, Within};
use crate::slots::Slots;

/// 障害と、それを起こす時刻。
#[derive(Clone, Copy)]
pub(crate) struct FaultAt {
    pub(crate) at: f64,
    pub(crate) fault: Fault,
}

/// Item の届き方。
#[derive(Clone, Copy)]
pub(crate) enum Arrivals {
    /// `limit` 件まで、`rate` で到着し続ける。
    Stream { rate: Rate, limit: u32 },
    /// `start` に `items` 件が揃っている。
    Batch { items: Count, start: Seconds },
}

/// Item を 1 回届ける仕事。
#[derive(Clone, Copy)]
struct Job {
    item: ItemId,
    attempt: AttemptId,
    /// この Item の何回目の attempt か。
    nth: Attempts,
    arrived: f64,
    service: f64,
}

#[derive(Clone, Copy)]
enum Event {
    /// 次の Item が 1 つ到着する。
    Next(Rate),
    /// 全 Item が一度に到着する。
    All(Count),
    /// 出力が Store に届くところまで処理が進んだ。
    EffectDue(Job, ProcId),
    Finish(Job, ProcId),
    Replicate(ItemId),
    Fault(Fault),
    StoreRecover,
}

/// 1 回の実行。時刻、待ち行列、枠、timer を持ち、`State` は kernel の `apply` だけで進める。
pub(crate) struct Driver {
    stage: Stage,
    draws: Draws,
    state: State,
    agenda: Agenda<Event, Job>,
    waiting: VecDeque<Job>,
    slots: Slots,
    /// Store の応答を待っている仕事。枠を持ったまま待つ。
    blocked: Vec<(Job, ProcId)>,
    /// kernel が受け付けなかった Store の障害の数。引き継ぎが終わったら起こす。
    store_failures_waiting: u32,
    /// Item の最初の書き込みが、最後に Store に届いた時刻。
    last_effect: f64,
    arrivals: u32,
    arrivals_left: u32,
    dispatched: u32,
    last_success: f64,
    within: Vec<Within>,
    live_timeouts: u32,
}

impl Driver {
    pub(crate) fn new(spec: &Spec, arrivals: Arrivals, faults: &[FaultAt], seed: u32) -> Driver {
        let stage = spec.stage();
        let mut driver = Driver {
            stage,
            draws: Draws::new(seed),
            state: State::initial(&stage, spec.faults()),
            agenda: Agenda::starting_at_zero(),
            waiting: VecDeque::new(),
            slots: Slots::all_free(stage.pool()),
            blocked: Vec::new(),
            store_failures_waiting: 0,
            last_effect: 0.0,
            arrivals: 0,
            arrivals_left: 0,
            dispatched: 0,
            last_success: 0.0,
            within: spec.slos().iter().filter_map(within).collect(),
            live_timeouts: 0,
        };
        match arrivals {
            Arrivals::Stream { rate, limit } => {
                driver.arrivals_left = limit;
                driver.schedule_next(rate);
            }
            Arrivals::Batch { items, start } => {
                driver.arrivals_left = items.get();
                driver.agenda.after(start.get(), Event::All(items));
            }
        }
        for fault in faults {
            driver.agenda.after(fault.at, Event::Fault(fault.fault));
        }
        driver
    }

    /// `until` より前に起きることを、すべて起こす。
    pub(crate) fn advance(&mut self, until: f64) {
        while let Some(next) = self.agenda.pop_before(until) {
            match next {
                Next::Event(event) => self.handle(event),
                Next::Timeout(job) => self.time_out(job),
            }
            self.start_waiting();
        }
    }

    /// これより後の到着を断る。
    pub(crate) fn stop_arrivals(&mut self) {
        self.arrivals_left = 0;
    }

    pub(crate) fn arrivals(&self) -> u32 {
        self.arrivals
    }

    pub(crate) fn accepts_arrivals(&self) -> bool {
        self.arrivals_left > 0
    }

    pub(crate) fn outcome(&self, item: ItemId) -> Option<Outcome> {
        self.state.outcome(item)
    }

    /// 最後に Item が成功した時刻と、Item の最初の書き込みが最後に Store に届いた時刻の、遅いほう。
    /// 書き込みの前に ack を返す構成では、成功は処理を始めた時刻で、書き込みはそのあとに届く (ADR-0055)。
    pub(crate) fn finished_at(&self) -> f64 {
        self.last_success.max(self.last_effect)
    }

    pub(crate) fn counts(&self) -> Counts {
        let mut counts = Counts {
            arrivals: self.arrivals,
            succeeded: 0,
            gave_up: 0,
            pending: 0,
            duplicates: 0,
            lost: lost_acked_work(&self.state).map(|_| 1).sum(),
            within: self.within.clone(),
            live_timeouts: self.live_timeouts,
        };
        for item in (0..self.arrivals).map(ItemId) {
            match self.outcome(item) {
                Some(Outcome::Succeeded) => counts.succeeded += 1,
                Some(Outcome::GaveUp) => counts.gave_up += 1,
                None => counts.pending += 1,
            }
            counts.duplicates += self.state.effects(item).saturating_sub(1);
        }
        counts
    }

    /// kernel が許すときだけ、1 手進める。進めたかどうかを返す。
    fn step(&mut self, action: Action) -> bool {
        let allowed = guard(&self.stage, &self.state, action, Timing::Spurious);
        if allowed {
            apply(&self.stage, &mut self.state, action);
        }
        allowed
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Next(rate) => {
                if self.accepts_arrivals() {
                    self.arrive();
                    self.schedule_next(rate);
                }
            }
            Event::All(items) => {
                for _ in 0..items.get() {
                    self.arrive();
                }
            }
            Event::EffectDue(job, proc) => self.effect(job, proc),
            Event::Finish(job, proc) => {
                if self.ack(job) {
                    self.slots.release(proc);
                }
            }
            Event::Replicate(item) => {
                self.step(Action::Replicate(item));
            }
            Event::Fault(Fault::ProcessorCrash) => self.crash(),
            Event::Fault(Fault::StoreFailure) => self.fail_store(),
            Event::StoreRecover => {
                if self.step(Action::StoreRecover) {
                    // 引き継ぎの最中に来た障害は、引き継ぎが終わった時点で起こす。待っていた書き込みより先である。
                    for _ in 0..mem::take(&mut self.store_failures_waiting) {
                        self.fail_store();
                    }
                    for (job, proc) in mem::take(&mut self.blocked) {
                        self.effect(job, proc);
                    }
                }
            }
        }
    }

    /// Store の障害を起こす。引き継ぎの最中は kernel が受け付けないので、引き継ぎが終わるまで待たせる。
    /// 黙って捨てると、2 回目の障害が、起きなかったことになる (ADR-0056)。
    fn fail_store(&mut self) {
        if self.step(Action::StoreFail) {
            if let StoreNodes::Standby { failover, .. } = self.stage.store().nodes() {
                self.agenda.after(failover.get(), Event::StoreRecover);
            }
        } else {
            self.store_failures_waiting += 1;
        }
    }

    fn schedule_next(&mut self, rate: Rate) {
        let gap = self.draws.gap(ItemId(self.arrivals), rate);
        self.agenda.after(gap, Event::Next(rate));
    }

    fn arrive(&mut self) {
        let item = ItemId(self.arrivals);
        self.arrivals += 1;
        self.arrivals_left -= 1;
        self.dispatch(item, 0, self.agenda.now());
    }

    /// すでに `delivered` 回届けた Item を、もう 1 回届ける。
    fn dispatch(&mut self, item: ItemId, delivered: u32, arrived: f64) -> bool {
        if let Ok(nth) = Attempts::try_new(delivered + 1)
            && self.step(Action::Dispatch(item))
        {
            let service = self.stage.pool().service();
            let job = Job {
                item,
                attempt: AttemptId(self.dispatched),
                nth,
                arrived,
                service: self.draws.service(item, nth, service),
            };
            self.dispatched += 1;
            if let Redelivery::ClientRetry { timeout } = self.stage.delivery().redelivery() {
                self.agenda.timeout_after(timeout.get(), job);
            }
            self.waiting.push_back(job);
            true
        } else {
            false
        }
    }

    fn time_out(&mut self, job: Job) {
        if self.outcome(job.item).is_some() {
            return;
        }
        if self.state.attempt(job.attempt).is_some() {
            self.live_timeouts += 1;
        }
        if !self.dispatch(job.item, job.nth.get(), job.arrived) {
            self.step(Action::GiveUp(job.item));
        }
    }

    /// 空いた枠に、待っている仕事を先頭から入れる。
    fn start_waiting(&mut self) {
        while let Some(proc) = self.slots.emptiest()
            && let Some(job) = self.waiting.pop_front()
        {
            if self.step(Action::Start(job.attempt, proc)) {
                self.start(job, proc);
            }
        }
    }

    fn start(&mut self, job: Job, proc: ProcId) {
        self.slots.occupy(proc);
        if let Redelivery::Visibility { timeout } = self.stage.delivery().redelivery() {
            self.agenda.timeout_after(timeout.get(), job);
        }
        let effect_after = match self.stage.delivery().ack() {
            AckOrder::AfterEffect { effect_at } => effect_at.get() * job.service,
            AckOrder::BeforeEffect => {
                self.ack(job);
                job.service
            }
        };
        self.agenda.after(effect_after, Event::EffectDue(job, proc));
    }

    fn effect(&mut self, job: Job, proc: ProcId) {
        let first = self.state.effects(job.item) == 0;
        if self.step(Action::Effect(job.attempt)) {
            // 2 回目からの書き込みは、重複である。出力が揃う時刻を遅らせない。
            if first {
                self.last_effect = self.agenda.now();
            }
            if let StoreNodes::Standby {
                replication: Replication::Async { lag },
                ..
            } = self.stage.store().nodes()
            {
                self.agenda.after(lag.get(), Event::Replicate(job.item));
            }
            match self.stage.delivery().ack() {
                AckOrder::AfterEffect { effect_at } => {
                    let rest = (1.0 - effect_at.get()) * job.service;
                    self.agenda.after(rest, Event::Finish(job, proc));
                }
                AckOrder::BeforeEffect => self.slots.release(proc),
            }
        } else if self.state.attempt(job.attempt).is_some() {
            self.blocked.push((job, proc));
        }
    }

    fn ack(&mut self, job: Job) -> bool {
        let undecided = self.outcome(job.item).is_none();
        let acked = self.step(Action::Ack(job.attempt));
        if acked && undecided {
            self.last_success = self.agenda.now();
            for within in &mut self.within {
                if self.agenda.now() - job.arrived <= within.threshold.get() {
                    within.succeeded += 1;
                }
            }
        }
        acked
    }

    /// 動いている処理役のうち、番号の最も小さいものを止める。空きが同じなら番号の小さい順に渡すので、仕事を多く持つ側になる。
    fn crash(&mut self) {
        let procs = 0..self.stage.pool().replicas().get();
        if let Some(proc) = procs
            .map(ProcId)
            .find(|&proc| self.step(Action::Crash(proc)))
        {
            self.slots.remove(proc);
        }
    }
}

fn within(slo: &Slo) -> Option<Within> {
    match *slo {
        Slo::Latency { threshold, .. } => Some(Within {
            threshold,
            succeeded: 0,
        }),
        Slo::Availability { .. } | Slo::Completion { .. } => None,
    }
}
