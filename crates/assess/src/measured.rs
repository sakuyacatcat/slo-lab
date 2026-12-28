use slo_model::{Fault, FaultTime, FaultsPerYear, Load, Ratio, Scenario, Seconds, Spec, Workload};
use slo_sim::{Completion, Counts, Simulated};

use crate::finding::{
    Basis, Estimate, Evidence, Finding, NonEmpty, Observed, Requirement, Verdict,
};
use crate::steady::Queue;

pub(crate) fn counts(simulated: &Simulated) -> &Counts {
    let (Simulated::Open { counts, .. } | Simulated::Backlog { counts, .. }) = simulated;
    counts
}

/// 場面ごとの観測を、場面の順の根拠と、いちばん悪い判定にまとめる。判定が `None` の場面は、判定に使わない。
///
/// 判定に使う場面が 1 つもなければ、何も測っていないので `Verdict::Undetermined` を返す。
pub(crate) fn scenes(
    observed: impl Iterator<Item = (Observed, Option<Verdict>)>,
) -> (Vec<Evidence>, Verdict) {
    let (evidence, verdicts): (Vec<_>, Vec<_>) = (0..=u32::MAX)
        .zip(observed)
        .map(|(scenario, (observed, verdict))| {
            let evidence = Evidence::Simulated {
                scenario,
                observed,
                verdict,
            };
            (evidence, verdict)
        })
        .unzip();
    let worst = verdicts.into_iter().flatten().max();
    (evidence, worst.unwrap_or(Verdict::Undetermined))
}

fn finding(
    requirement: Requirement,
    observed: impl Iterator<Item = (Observed, Option<Verdict>)>,
) -> Option<Finding> {
    let (evidence, verdict) = scenes(observed);
    Some(Finding {
        requirement,
        verdict,
        evidence: NonEmpty::from_vec(evidence)?,
        assumptions: Vec::new(),
    })
}

/// 到着した全 Item のうち、閾値以内に成功した割合が、障害のないどの場面でも `objective` 以上か。
///
/// 障害のある場面は、割合を見せるだけで、判定に使わない。観測の長さで割合が変わるからである (ADR-0030)。
/// `index` は、`Spec` の `Slo::Latency` の中で何番目かを 0 から数えた値。
///
/// 障害のない場面の構成が、長く続くと満たせないことが待ち行列の式で分かれば、観測によらず、満たさないと答える (ADR-0052)。
pub(crate) fn latency(
    spec: &Spec,
    requirement: Requirement,
    threshold: Seconds,
    objective: Ratio,
    index: usize,
    simulated: &[Simulated],
) -> Option<Finding> {
    let unsteady = |scenario: &Scenario| {
        Queue::after(spec, scenario)
            .filter(|_| scenario.faults().is_empty())
            .and_then(|queue| queue.latency(threshold.get(), objective.get()))
    };
    let observe = |(scenario, run): (&Scenario, _)| {
        let counts = counts(run);
        let measured = match counts.within.get(index) {
            Some(within) if counts.arrivals > 0 => {
                let met =
                    f64::from(within.succeeded) >= objective.get() * f64::from(counts.arrivals);
                let verdict = if met { Verdict::Met } else { Verdict::NotMet };
                (
                    Observed::Within {
                        succeeded: within.succeeded,
                        arrivals: counts.arrivals,
                    },
                    scenario.faults().is_empty().then_some(verdict),
                )
            }
            _ => (Observed::NotMeasured, Some(Verdict::Undetermined)),
        };
        match (measured, unsteady(scenario)) {
            // 観測が満たさないと言っていれば、観測を見せる。
            ((_, verdict), Some(unsteady)) if verdict != Some(Verdict::NotMet) => {
                (Observed::Unsteady(unsteady), Some(Verdict::NotMet))
            }
            (measured, _) => measured,
        }
    };
    finding(
        requirement,
        spec.scenarios().iter().zip(simulated).map(observe),
    )
}

/// 全 Item が成功して `deadline` までに終わるか。
///
/// 目標の割合と障害の頻度がどちらも書いてあれば、1 回の実行が期限に間に合う確率を見積もり、目標と比べる (ADR-0048)。
/// そのときは、障害のある場面を、完了を見せるだけにして、判定に使わない。障害のない場面は、判定に使う。
/// どちらかがなければ、どの場面でも間に合うことを求める。
pub(crate) fn completion(
    spec: &Spec,
    requirement: Requirement,
    deadline: Seconds,
    on_time: Option<Ratio>,
    simulated: &[Simulated],
) -> Option<Finding> {
    let estimating = spec.faults_per_year().zip(on_time);
    let observe = |(scenario, run): (&Scenario, &Simulated)| match run {
        Simulated::Backlog {
            completion,
            worst_fault_times,
            ..
        } => {
            let verdict = if in_time(*completion, deadline) {
                Verdict::Met
            } else {
                Verdict::NotMet
            };
            let observed = Observed::Completion {
                completion: *completion,
                worst_fault_times: worst_fault_times.clone(),
            };
            let judged = estimating.is_none() || scenario.faults().is_empty();
            (observed, judged.then_some(verdict))
        }
        // 到着が続く実行に、終わる時刻はない。
        Simulated::Open { .. } => (Observed::NotMeasured, Some(Verdict::Undetermined)),
    };
    let runs = || spec.scenarios().iter().zip(simulated);
    let (mut evidence, verdicts): (Vec<_>, Vec<_>) = (0..=u32::MAX)
        .zip(runs().map(observe))
        .map(|(scenario, (observed, verdict))| {
            let evidence = Evidence::Simulated {
                scenario,
                observed,
                verdict,
            };
            (evidence, verdict)
        })
        .unzip();
    let judged = verdicts.into_iter().flatten().max();
    let verdict = match estimating {
        None => judged.unwrap_or(Verdict::Undetermined),
        Some((rates, objective)) => {
            let (estimate, estimated) = on_time_estimate(spec, deadline, rates, objective, runs());
            evidence.push(Evidence::Estimated {
                basis: Basis::Load(Load::Backlog),
                estimate,
                verdict: estimated,
            });
            judged.map_or(estimated, |judged| judged.max(estimated))
        }
    };
    Some(Finding {
        requirement,
        verdict,
        evidence: NonEmpty::from_vec(evidence)?,
        assumptions: Vec::new(),
    })
}

fn in_time(completion: Completion, deadline: Seconds) -> bool {
    matches!(completion, Completion::At(at) if at.get() <= deadline.get())
}

/// 1 回の実行が期限に間に合う確率を、下から見積もる (ADR-0048)。
///
/// 間に合わない実行は、次のどちらかである。期限までに障害が 2 回以上起きる。または、障害が 1 回だけ、遅れる時刻に起きる。
/// 遅れる時刻は、障害のない実行のあいだにある。実行が終わったあとの障害は、何も遅らせない。
///
/// - 障害のない場面から、実行の長さを読む。遅れる時刻に障害が起きる見込みは、「実行のあいだに起きる見込みの回数 × 遅れる時刻の割合」以下である。
///   割合は、その障害だけを `Sweep` で試す場面の、時刻ごとの完了から読む。
/// - 期限までに 2 回以上起きる確率は、始めから期限までに起きる見込みの回数 `Λ` の 2 乗の半分以下である (ADR-0057)。
///   障害が 1 回起きた実行は長くなるので、実行の長さではなく、期限までの長さで数える。
fn on_time_estimate<'a>(
    spec: &Spec,
    deadline: Seconds,
    rates: FaultsPerYear,
    objective: Ratio,
    runs: impl Iterator<Item = (&'a Scenario, &'a Simulated)> + Clone,
) -> (Estimate, Verdict) {
    let unknown = (Estimate::Unknown, Verdict::Undetermined);
    let Workload::Backlog { start, .. } = spec.workload() else {
        return unknown;
    };
    // 障害のない場面の完了。いくつかあれば、いちばん遅いもの。
    let fault_free = runs
        .clone()
        .filter(|(scenario, _)| scenario.faults().is_empty())
        .filter_map(|(_, run)| match run {
            Simulated::Backlog { completion, .. } => Some(*completion),
            Simulated::Open { .. } => None,
        })
        .reduce(|a, b| match (a, b) {
            (Completion::At(a), Completion::At(b)) if a.get() >= b.get() => Completion::At(a),
            (Completion::At(_), later) => later,
            (never, _) => never,
        });
    let Some(fault_free) = fault_free else {
        return unknown;
    };
    let answer = |on_time: f64, faults: f64| {
        let estimate = Estimate::OnTime {
            on_time,
            objective: objective.get(),
            faults,
        };
        let verdict = if on_time >= objective.get() {
            Verdict::Met
        } else {
            Verdict::NotMet
        };
        (estimate, verdict)
    };
    let Completion::At(end) = fault_free else {
        // 障害がなくても終わらない。間に合う実行はない。
        return answer(0.0, 0.0);
    };
    let Ok(length) = Seconds::try_new(end.get() - start.get()) else {
        return unknown;
    };
    // 始めから期限までの長さ。期限が始めより前なら、障害のない実行も間に合わない。
    let until_deadline = Seconds::try_new(deadline.get() - start.get()).ok();
    let mut by_deadline = 0.0;
    let mut late = 0.0;
    for fault in [Fault::ProcessorCrash, Fault::StoreFailure] {
        let times = rates.of(fault).within(length);
        if times > 0.0 {
            let Some(share) = late_share(runs.clone(), fault, deadline) else {
                return unknown;
            };
            late += times * share;
            by_deadline += until_deadline.map_or(0.0, |window| rates.of(fault).within(window));
        }
    }
    if !in_time(fault_free, deadline) {
        return answer(0.0, by_deadline);
    }
    answer(
        (1.0 - late - by_deadline * by_deadline / 2.0).max(0.0),
        by_deadline,
    )
}

/// `fault` だけを `Sweep` で試す場面から読んだ、遅れる時刻の割合。
/// そのような場面がいくつかあれば、いちばん大きい割合。なければ `None`。
///
/// 試した時刻は、実行の始めから終わりまでを等分した点である。隣り合う 2 点のどちらかが遅れれば、そのあいだの時刻は、すべて遅れるものとして数える。
/// 遅れる時刻が、試した点のあいだに隠れていても、点の片方が遅れていれば、小さく見積もらない (ADR-0054)。
/// 1 点だけなら、その点が遅れるかどうかで、全部か 0 かにする。
fn late_share<'a>(
    runs: impl Iterator<Item = (&'a Scenario, &'a Simulated)>,
    fault: Fault,
    deadline: Seconds,
) -> Option<f64> {
    runs.filter(|(scenario, _)| {
        matches!(
            scenario.faults(),
            [only] if only.fault() == fault && matches!(only.at(), FaultTime::Sweep { .. })
        )
    })
    .filter_map(|(_, run)| match run {
        Simulated::Backlog { swept, .. } if !swept.is_empty() => {
            let late: Vec<_> = swept
                .iter()
                .map(|completion| !in_time(*completion, deadline))
                .collect();
            Some(match late.as_slice() {
                [only] => ratio(usize::from(*only), 1),
                points => ratio(
                    points
                        .windows(2)
                        .filter(|pair| pair.contains(&true))
                        .count(),
                    points.len().saturating_sub(1),
                ),
            })
        }
        _ => None,
    })
    .reduce(f64::max)
}

/// `part` 個が `whole` 個に占める割合。場面の時刻の数は 64 までなので、`u32` に収まる。
fn ratio(part: usize, whole: usize) -> f64 {
    let number = |count: usize| u32::try_from(count).map_or(f64::from(u32::MAX), f64::from);
    number(part) / number(whole)
}
