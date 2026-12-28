use std::collections::VecDeque;
use std::mem;
use std::ops::{Range, RangeInclusive};

use slo_kernel::{ItemId, Outcome};
use slo_model::{FaultTime, Load, Rate, Seconds, Spec, TimedFault};

use crate::driver::{Arrivals, Driver, FaultAt};
use crate::limit::RunLimit;
use crate::outcome::{Incident, Recovery, Simulated};

/// 最後の障害のあと、障害がなければ始めから、少なくともこの秒数は観測する。
///
/// 障害で処理能力が負荷をわずかに下回ると、失敗は列が伸びきってから始まる。直後の静かな 30 秒を回復と取り違えない。
const MIN_SECONDS: f64 = 240.0;

/// 障害による失敗がこの秒数続けて 0 なら、回復したとみなす。
const QUIET_SECONDS: u32 = 30;

pub(crate) fn simulate(
    spec: &Spec,
    normal: Rate,
    peak: Rate,
    seed: u32,
    limit: RunLimit,
) -> Vec<Simulated> {
    let driver = |rate: Rate, faults: &[FaultAt]| {
        let limit = limit.arrivals();
        Driver::new(spec, Arrivals::Stream { rate, limit }, faults, seed)
    };
    // 障害なしの実行は、同じ負荷の場面で使い回す。
    let mut normal = (normal, None);
    let mut peak = (peak, None);
    spec.scenarios()
        .iter()
        .map(|scenario| {
            let (rate, baseline) = if scenario.load() == Load::Peak {
                &mut peak
            } else {
                &mut normal
            };
            let faults: Vec<_> = scenario.faults().iter().filter_map(placed).collect();
            let run = driver(*rate, &faults);
            match faults.iter().map(|fault| fault.at).reduce(f64::max) {
                None => fault_free(run, limit),
                Some(last_fault) => {
                    let baseline = baseline.get_or_insert_with(|| Baseline {
                        driver: driver(*rate, &[]),
                        clock: 1..=limit.seconds(),
                    });
                    until_recovery(run, last_fault, baseline, limit)
                }
            }
        })
        .collect()
}

/// 到着が続く場面に `Sweep` は書けない (ADR-0023)。
fn placed(timed: &TimedFault) -> Option<FaultAt> {
    match timed.at() {
        FaultTime::At(at) => Some(FaultAt {
            at: at.get(),
            fault: timed.fault(),
        }),
        FaultTime::Sweep { .. } => None,
    }
}

fn fault_free(mut run: Driver, limit: RunLimit) -> Simulated {
    let (observed_seconds, _) = observe(&mut run, MIN_SECONDS, limit, |_, _| true);
    Simulated::Open {
        observed_seconds,
        counts: run.counts(),
        incident: None,
    }
}

fn until_recovery(
    mut run: Driver,
    last_fault: f64,
    baseline: &mut Baseline,
    limit: RunLimit,
) -> Simulated {
    let mut watch = Watch::new(last_fault);
    let (observed_seconds, stop) =
        observe(&mut run, last_fault + MIN_SECONDS, limit, |run, second| {
            watch.recovered(run, second, baseline)
        });
    let counts = run.counts();
    let recovery = match (stop, watch.quiet) {
        _ if f64::from(observed_seconds) <= last_fault => Recovery::FaultNotReached,
        (Stop::Recovered, Some(quiet)) => Recovery::Recovered {
            after: quiet.after,
            extra_failures: quiet.extra_failures,
        },
        // 最後の障害のあと `MIN_SECONDS` を見届けて、それでも失敗が収まらない。
        (Stop::Seconds, _) if f64::from(observed_seconds) >= last_fault + MIN_SECONDS => {
            Recovery::DoesNotRecover
        }
        // 見届ける長さに足りない。到着の件数の上限で止まったか、障害が遅くて秒数の上限が先に来た。
        // 直後に 30 秒静かでも、回復したとは言わない。失敗が続いていても、回復しないとは言わない (ADR-0038、ADR-0053)。
        _ => Recovery::CutShort,
    };
    Simulated::Open {
        observed_seconds,
        incident: Some(Incident {
            baseline_failures: (0..counts.arrivals)
                .filter_map(|item| baseline.outcome(ItemId(item)))
                .map(failure)
                .sum(),
            recovery,
        }),
        counts,
    }
}

/// 観測をやめた理由。
#[derive(Clone, Copy)]
enum Stop {
    /// `until` まで見て、`done` になった。
    Recovered,
    /// 秒数の上限まで見た。
    Seconds,
    /// 秒数の上限より前に、到着の件数の上限に届いた。
    Arrivals,
}

/// 1 秒ずつ、`until` まで、それでも `done` でなければ `done` になるまで進めて、到着を止める。
/// 到着を受け付けた秒数と、やめた理由を返す。
fn observe(
    run: &mut Driver,
    until: f64,
    limit: RunLimit,
    mut done: impl FnMut(&Driver, u32) -> bool,
) -> (u32, Stop) {
    let mut observed = 0;
    let mut stop = Stop::Seconds;
    for second in 1..=limit.seconds() {
        if !run.accepts_arrivals() {
            stop = Stop::Arrivals;
            break;
        }
        run.advance(second.into());
        observed = second;
        if done(run, second) && f64::from(second) >= until {
            stop = Stop::Recovered;
            break;
        }
    }
    // 残った Item の結末を、上限の時刻まで待つ。
    run.stop_arrivals();
    run.advance(limit.seconds().into());
    (observed, stop)
}

fn failure(outcome: Outcome) -> u32 {
    u32::from(outcome == Outcome::GaveUp)
}

/// 障害だけを除いた実行。聞かれた Item の結末が決まるところまで進める。
struct Baseline {
    driver: Driver,
    /// これから進める時刻。上限の時刻で尽きる。
    clock: RangeInclusive<u32>,
}

impl Baseline {
    /// 上限の時刻までに決まらなければ `None`。
    fn outcome(&mut self, item: ItemId) -> Option<Outcome> {
        loop {
            let outcome = self.driver.outcome(item);
            if outcome.is_some() {
                return outcome;
            }
            self.driver.advance(self.clock.next()?.into());
        }
    }
}

/// 到着した秒ごとに障害ありとなしの失敗を比べ、回復を待つ。
struct Watch {
    last_fault: f64,
    /// これまでに到着した件数。
    arrived: u32,
    /// まだ比べていない秒。
    seconds: VecDeque<Second>,
    /// 比べ終えた秒の失敗の合計。
    failed: Failed,
    quiet: Option<Quiet>,
}

struct Second {
    /// この秒の始まりの時刻。
    start: f64,
    /// この秒に到着した Item の番号。
    items: Range<u32>,
}

#[derive(Clone, Copy, Default)]
struct Failed {
    run: u32,
    baseline: u32,
}

/// いま続いている、障害による失敗のない秒の連なり。
#[derive(Clone, Copy)]
struct Quiet {
    seconds: u32,
    after: Seconds,
    extra_failures: u32,
}

impl Quiet {
    fn long_enough(self) -> bool {
        self.seconds >= QUIET_SECONDS
    }
}

impl Second {
    /// 結末の決まっていない Item があれば `None`。
    fn failed(&self, run: &Driver, baseline: &mut Baseline) -> Option<Failed> {
        let items = || self.items.clone().map(ItemId);
        Some(Failed {
            run: items()
                .map(|item| run.outcome(item).map(failure))
                .sum::<Option<_>>()?,
            baseline: items()
                .map(|item| baseline.outcome(item).map(failure))
                .sum::<Option<_>>()?,
        })
    }
}

impl Watch {
    fn new(last_fault: f64) -> Watch {
        Watch {
            last_fault,
            arrived: 0,
            seconds: VecDeque::new(),
            failed: Failed::default(),
            quiet: None,
        }
    }

    /// `run` を `end` 秒まで進めるたびに呼ぶ。
    fn recovered(&mut self, run: &Driver, end: u32, baseline: &mut Baseline) -> bool {
        let before = mem::replace(&mut self.arrived, run.arrivals());
        self.seconds.push_back(Second {
            start: f64::from(end) - 1.0,
            items: before..self.arrived,
        });
        while let Some(second) = self.seconds.front()
            && let Some(failed) = second.failed(run, baseline)
        {
            self.compare(second.start, failed);
            self.seconds.pop_front();
        }
        self.quiet.is_some_and(Quiet::long_enough)
    }

    fn compare(&mut self, start: f64, failed: Failed) {
        let quiet = self.quiet.or_else(|| {
            // 障害より前の秒からは数え始めない。
            let after = Seconds::try_new(start - self.last_fault).ok()?;
            Some(Quiet {
                seconds: 0,
                after,
                extra_failures: self.failed.run.saturating_sub(self.failed.baseline),
            })
        });
        self.quiet = quiet
            .filter(|_| failed.run <= failed.baseline)
            .map(|quiet| Quiet {
                seconds: quiet.seconds + 1,
                ..quiet
            });
        self.failed.run += failed.run;
        self.failed.baseline += failed.baseline;
    }
}
