use slo_model::{Count, Fault, FaultTime, Seconds, Spec, TimedFault};

use crate::driver::{Arrivals, Driver, FaultAt};
use crate::outcome::{Completion, Counts, Simulated, Within};

pub(crate) fn simulate(
    spec: &Spec,
    items: Count,
    start: Seconds,
    faults: &[TimedFault],
    seed: u32,
) -> Simulated {
    let run = |faults: &[FaultAt]| {
        let mut driver = Driver::new(spec, Arrivals::Batch { items, start }, faults, seed);
        // 届ける回数に上限があるので、起きることはいつか尽きる。
        driver.advance(f64::INFINITY);
        let counts = driver.counts();
        Finished {
            // 成功した Item の書き込みが失われていれば、出力は揃っていない。完了とは言わない (ADR-0055)。
            completed_at: (counts.succeeded == counts.arrivals && counts.lost == 0)
                .then_some(driver.finished_at()),
            counts,
            swept_at: Vec::new(),
            each: Vec::new(),
        }
    };

    let mut placed = Vec::new();
    let mut swept = Vec::new();
    for timed in faults {
        let fault = timed.fault();
        match timed.at() {
            FaultTime::At(at) => placed.push(FaultAt {
                at: at.get(),
                fault,
            }),
            FaultTime::Sweep { points } => swept.push((fault, points)),
        }
    }

    let finished = if swept.is_empty() {
        run(&placed)
    } else {
        let fault_free = run(&[]);
        match fault_free.completed_at {
            Some(end) => {
                // 時刻を決めた障害で実行が延びるなら、延びた終わりまでを試す (ADR-0060)。
                let end = if placed.is_empty() {
                    end
                } else {
                    extended(&run(&placed), end)
                };
                worst(&run, &placed, &swept, (start.get(), end))
            }
            // 終わらない実行は等分できない。障害がなくても完了しないことが答えになる。
            None => fault_free,
        }
    };
    Simulated::Backlog {
        worst_fault_times: finished
            .swept_at
            .iter()
            .filter_map(|&at| Seconds::try_new(at).ok())
            .collect(),
        counts: finished.counts,
        completion: completion(finished.completed_at),
        swept: finished.each.into_iter().map(completion).collect(),
    }
}

fn completion(completed_at: Option<f64>) -> Completion {
    completed_at.map_or(Completion::Never, |at| match Seconds::try_new(at) {
        Ok(at) => Completion::At(at),
        Err(_) => Completion::AfterMaxSeconds,
    })
}

struct Finished {
    counts: Counts,
    /// 成功しない Item が残れば `None`。
    completed_at: Option<f64>,
    /// この結果を出した、`Sweep` の障害の時刻。`swept` と同じ順。
    swept_at: Vec<f64>,
    /// `Sweep` の時刻の組ごとの、完了の時刻。試した順。`Sweep` のない実行では空。
    each: Vec<Option<f64>>,
}

/// `finished` が `end` より後に終わるなら、その時刻。終わらない実行と、早く終わる実行では、`end` のまま。
fn extended(finished: &Finished, end: f64) -> f64 {
    finished.completed_at.map_or(end, |at| at.max(end))
}

/// `swept` の障害の時刻のすべての組を試し、数ごとに最悪の値を採る。
///
/// `span` は、ここまでに置いた障害 `placed` のもとでの、実行の始めと終わり。
/// 障害を 1 つ置くと、実行が延びる。次の `Sweep` は、延びた終わりまでを試す。やり直しの最中に起きる障害を、見逃さないためである (ADR-0060)。
fn worst(
    run: &impl Fn(&[FaultAt]) -> Finished,
    placed: &[FaultAt],
    swept: &[(Fault, Count)],
    span: (f64, f64),
) -> Finished {
    let Some((&(fault, points), rest)) = swept.split_first() else {
        let mut finished = run(placed);
        finished.each = vec![finished.completed_at];
        return finished;
    };
    let (start, end) = span;
    // 時刻は、障害のない実行の始めから終わりまでを等分した点で、両端を含む。1 点なら、始めだけを試す。
    // checkpoint のある構成は、始めの障害がいちばん遅くなる。ない構成は、終わりの直前がいちばん遅くなる (ADR-0054)。
    // 終わりの時刻の障害は、同じ時刻の完了より先に起きる。先に予約した出来事が、先に起きるからである。
    // 始めと終わりの重みで混ぜる。両端は、丸めの誤差なしに、ちょうど `start` と `end` になる。
    let last = points.get().saturating_sub(1).max(1);
    let at_point = |point: u32| {
        let share = f64::from(point) / f64::from(last);
        let at = start * (1.0 - share) + end * share;
        let placed = [placed, &[FaultAt { at, fault }]].concat();
        // 残りの `Sweep` がなければ、延びた終わりは使わない。走らせない。
        let end = if rest.is_empty() {
            end
        } else {
            extended(&run(&placed), end)
        };
        let mut finished = worst(run, &placed, rest, (start, end));
        finished.swept_at.insert(0, at);
        finished
    };
    (1..points.get()).map(at_point).fold(at_point(0), worse)
}

/// 件数は、数ごとに悪いほうを採る。障害の時刻は、完了が遅いほうの組を残す。
/// 成功しない Item が残る組は、どの時刻に終わる組よりも遅い。同じ遅さなら `a` を残す。
fn worse(a: Finished, b: Finished) -> Finished {
    let b_is_later = match (a.completed_at, b.completed_at) {
        (Some(a), Some(b)) => b > a,
        (Some(_), None) => true,
        (None, _) => false,
    };
    Finished {
        counts: worse_counts(&a.counts, &b.counts),
        completed_at: a.completed_at.zip(b.completed_at).map(|(a, b)| a.max(b)),
        swept_at: if b_is_later { b.swept_at } else { a.swept_at },
        each: [a.each, b.each].concat(),
    }
}

fn worse_counts(a: &Counts, b: &Counts) -> Counts {
    Counts {
        arrivals: a.arrivals,
        succeeded: a.succeeded.min(b.succeeded),
        gave_up: a.gave_up.max(b.gave_up),
        pending: a.pending.max(b.pending),
        duplicates: a.duplicates.max(b.duplicates),
        lost: a.lost.max(b.lost),
        within: a
            .within
            .iter()
            .zip(&b.within)
            .map(|(a, b)| Within {
                threshold: a.threshold,
                succeeded: a.succeeded.min(b.succeeded),
            })
            .collect(),
        live_timeouts: a.live_timeouts.max(b.live_timeouts),
    }
}
