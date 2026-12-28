use slo_model::{Fault, FaultsPerYear, Load, Ratio, Scenario, Seconds, Spec, Workload};
use slo_sim::{Incident, Recovery, Simulated};

use crate::capacity;
use crate::finding::{
    Assumption, AssumptionKind, Basis, Estimate, Evidence, Finding, IncidentAllowance, NonEmpty,
    Observed, Quantity, Requirement, Tested, Unsteady, Verdict,
};
use crate::measured::scenes;
use crate::steady::Queue;

/// エラーバジェット。失敗してよい割合と、SLO の期間に到着する件数。
#[derive(Clone, Copy)]
struct Budget {
    ratio: f64,
    arrivals_in_window: f64,
}

impl Budget {
    fn items(self) -> f64 {
        self.arrivals_in_window * self.ratio
    }

    /// `arrivals` 件のうち `failed` 件が失敗する割合は、予算を超えるか。
    fn exceeded_by(self, failed: u32, arrivals: u32) -> bool {
        f64::from(failed) > self.ratio * f64::from(arrivals)
    }
}

/// 場面ごとに、失敗がエラーバジェットに収まるか、障害を何回まで許容できるかを答える。
pub(crate) fn finding(
    spec: &Spec,
    requirement: Requirement,
    objective: Ratio,
    window: Seconds,
    simulated: &[Simulated],
) -> Finding {
    let ratio = 1.0 - objective.get();
    let computed = |quantity, value| Evidence::Computed { quantity, value };
    let budget_seconds = computed(Quantity::ErrorBudgetSeconds, window.get() * ratio);
    // 到着が続かない workload に `Slo::Availability` は書けない (ADR-0023)。
    let Workload::Open { normal, peak } = spec.workload() else {
        return Finding {
            requirement,
            verdict: Verdict::Undetermined,
            evidence: NonEmpty::new(budget_seconds, Vec::new()),
            assumptions: Vec::new(),
        };
    };
    let budget = |load| {
        let rate = if load == Load::Peak { peak } else { normal };
        Budget {
            ratio,
            arrivals_in_window: rate.get() * window.get(),
        }
    };

    let healthy = capacity::per_second(spec.stage().pool(), 0);
    let attempts = f64::from(spec.stage().delivery().max_attempts().get());
    let mut evidence = Vec::new();
    for (load, rate) in [(Load::Normal, normal), (Load::Peak, peak)] {
        evidence.extend([
            computed(Quantity::ErrorBudgetItems { load }, budget(load).items()),
            computed(
                Quantity::RecoveryMargin { load },
                healthy - attempts * rate.get(),
            ),
        ]);
    }

    // 場面の障害のあとに残る構成が、長く続くと満たせないなら、その理由 (ADR-0052)。
    let unsteady = |scenario: &Scenario| {
        Queue::after(spec, scenario).and_then(|queue| queue.availability(ratio, window.get()))
    };
    let (observed, verdict) = scenes(
        spec.scenarios()
            .iter()
            .zip(simulated)
            .map(|(scenario, run)| {
                match (observe(run, budget(scenario.load())), unsteady(scenario)) {
                    // 観測が満たさないと言っていれば、観測を見せる。
                    ((_, verdict), Some(unsteady)) if verdict != Verdict::NotMet => {
                        (Observed::Unsteady(unsteady), Verdict::NotMet)
                    }
                    (observed, _) => observed,
                }
            })
            .map(|(observed, verdict)| (observed, Some(verdict))),
    );
    let at_most = observed.iter().any(|evidence| {
        matches!(
            evidence,
            Evidence::Simulated {
                observed: Observed::Incident(IncidentAllowance::AtMost { .. }),
                ..
            }
        )
    });
    evidence.extend(observed);

    // 構成に障害の頻度が書いてあれば、期間の失敗を見積もる。
    let estimates: Vec<_> = spec
        .faults_per_year()
        .map(|rates| {
            let measured = |load| {
                let runs = || {
                    spec.scenarios()
                        .iter()
                        .zip(simulated)
                        .filter(move |(scenario, _)| scenario.load() == load)
                        .map(|(scenario, run)| (scenario, run, unsteady(scenario)))
                };
                runs().next().map(|_| measure(runs(), rates, window))
            };
            let (normal, peak) = (measured(Load::Normal), measured(Load::Peak));
            match spec.peak_share() {
                // ピークが占める時間の割合が書いてあれば、通常とピークを混ぜて、1 つにする (ADR-0049)。
                Some(share) => {
                    let share = share.get();
                    let mixed = mix(
                        [
                            (1.0 - share, normal, budget(Load::Normal)),
                            (share, peak, budget(Load::Peak)),
                        ],
                        ratio,
                    );
                    vec![(Basis::Mixed { peak_share: share }, mixed)]
                }
                // なければ、場面のある負荷ごとに、その負荷がずっと続くとして見積もる。
                None => [(Load::Normal, normal), (Load::Peak, peak)]
                    .into_iter()
                    .filter_map(|(load, measured)| {
                        let whole = mix([(1.0, Some(measured?), budget(load))], ratio);
                        Some((Basis::Load(load), whole))
                    })
                    .collect(),
            }
        })
        .unwrap_or_default();
    let verdict = estimates
        .iter()
        .map(|&(_, (_, verdict))| verdict)
        .fold(verdict, Verdict::max);
    let sums_incidents = spec.faults_per_year().is_some_and(|rates| {
        [Fault::ProcessorCrash, Fault::StoreFailure]
            .into_iter()
            .any(|fault| rates.of(fault).get() > 0.0)
    });
    evidence.extend(estimates.into_iter().map(|(basis, (estimate, verdict))| {
        Evidence::Estimated {
            basis,
            estimate,
            verdict,
        }
    }));
    Finding {
        requirement,
        verdict,
        evidence: NonEmpty::new(budget_seconds, evidence),
        assumptions: if at_most || sums_incidents {
            vec![Assumption {
                kind: AssumptionKind::RestoredBetweenIncidents,
                tested: Tested::NotTested,
            }]
        } else {
            Vec::new()
        },
    }
}

fn observe(run: &Simulated, budget: Budget) -> (Observed, Verdict) {
    let &Simulated::Open {
        observed_seconds,
        ref counts,
        incident,
    } = run
    else {
        return (Observed::NotMeasured, Verdict::Undetermined);
    };
    let arrivals = counts.arrivals;
    if arrivals == 0 {
        return (Observed::NotMeasured, Verdict::Undetermined);
    }
    let within_budget = |exceeded| {
        if exceeded {
            Verdict::NotMet
        } else {
            Verdict::Met
        }
    };
    match incident {
        None => {
            let failed = arrivals.saturating_sub(counts.succeeded);
            (
                Observed::Steady { failed, arrivals },
                within_budget(budget.exceeded_by(failed, arrivals)),
            )
        }
        Some(incident) => {
            let allowance = allowance(incident, arrivals, observed_seconds, budget);
            let verdict = match allowance {
                IncidentAllowance::BaselineOverBudget { .. }
                | IncidentAllowance::DoesNotRecover { .. } => Verdict::NotMet,
                IncidentAllowance::FaultNotReached { .. } | IncidentAllowance::CutShort { .. } => {
                    Verdict::Undetermined
                }
                IncidentAllowance::Unlimited => Verdict::Met,
                IncidentAllowance::AtMost { times, .. } => within_budget(times == 0),
            };
            (Observed::Incident(allowance), verdict)
        }
    }
}

/// 障害 1 回が失う Item の数。悪い順に大きい。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Loss {
    Items(u32),
    /// 測りきれなかった。
    Unknown,
    /// 失敗が収まらない。
    Unbounded,
}

/// 1 つの負荷の場面から読んだ、見積もりの材料。
#[derive(Clone, Copy)]
struct Measured {
    /// 障害がなくても失敗する割合。
    baseline: f64,
    /// 障害の種類ごとの「期間に起きる見込みの回数 × 1 回の損失」の和。
    incidents: f64,
    /// 損失が読めなかった障害のうち、いちばん悪いもの。どれも読めたら `Loss::Items`。
    worst: Loss,
}

/// 場面と、その実行と、場面の障害のあとに残る構成が長く続くと満たせない理由。
type Run<'a> = (&'a Scenario, &'a Simulated, Option<Unsteady>);

/// 1 つの負荷の場面から、見積もりの材料を読む (ADR-0046)。`runs` は、その負荷の場面と実行。
///
/// 障害がなくても失敗する割合は、場面のうち、いちばん大きいものを使う。
/// 障害 1 回の損失は、その障害だけを 1 回起こす場面から読む。そのような場面がいくつかあれば、いちばん悪いものを使う。
/// 頻度が 0 の障害は、数えない。場面も要らない。
fn measure<'a>(
    runs: impl Iterator<Item = Run<'a>> + Clone,
    rates: FaultsPerYear,
    window: Seconds,
) -> Measured {
    let baseline = runs
        .clone()
        .filter_map(|(_, run, _)| baseline_ratio(run))
        .fold(0.0, f64::max);
    let mut incidents = 0.0;
    // 障害のない場面の構成が、長く続くと満たせないなら、失敗に上限がない (ADR-0052)。
    let mut worst = if runs
        .clone()
        .any(|(scenario, _, unsteady)| scenario.faults().is_empty() && unsteady.is_some())
    {
        Loss::Unbounded
    } else {
        Loss::Items(0)
    };
    for fault in [Fault::ProcessorCrash, Fault::StoreFailure] {
        let times = rates.of(fault).within(window);
        if times > 0.0 {
            match loss_of(runs.clone(), fault) {
                Loss::Items(items) => incidents += times * f64::from(items),
                unmeasured => worst = worst.max(unmeasured),
            }
        }
    }
    Measured {
        baseline,
        incidents,
        worst,
    }
}

/// 負荷ごとの材料を、時間の重みで混ぜて、期間の失敗を見積もる。`ratio` は、失敗してよい割合。
///
/// `loads` は、時間の重み、その負荷の材料、その負荷がずっと続くとしたときの予算。重みの和は 1 である。
/// 障害は、時間のどこにも同じように起きる。重み `w` の負荷のあいだに起きる障害は、期間の見込みの回数の `w` 倍である。
/// 重みが 0 の負荷は、数えない。場面も要らない。重みのある負荷に場面がなければ、見積もれない。
fn mix<const N: usize>(
    loads: [(f64, Option<Measured>, Budget); N],
    ratio: f64,
) -> (Estimate, Verdict) {
    let mut arrivals = 0.0;
    let mut failures = 0.0;
    let mut worst = Loss::Items(0);
    for (weight, measured, budget) in loads {
        if weight > 0.0 {
            arrivals += weight * budget.arrivals_in_window;
            match measured {
                Some(measured) => {
                    failures += weight
                        * (measured.baseline * budget.arrivals_in_window + measured.incidents);
                    worst = worst.max(measured.worst);
                }
                None => worst = worst.max(Loss::Unknown),
            }
        }
    }
    let budget = arrivals * ratio;
    match worst {
        Loss::Unbounded => (Estimate::Unbounded, Verdict::NotMet),
        Loss::Unknown => (Estimate::Unknown, Verdict::Undetermined),
        Loss::Items(_) => {
            let estimate = Estimate::Expected {
                failures,
                budget,
                availability: (1.0 - failures / arrivals).max(0.0),
            };
            let verdict = if failures > budget {
                Verdict::NotMet
            } else {
                Verdict::Met
            };
            (estimate, verdict)
        }
    }
}

/// 障害がなくても失敗する割合。何も到着しなかった実行と、到着が続かない実行からは読めない。
fn baseline_ratio(run: &Simulated) -> Option<f64> {
    let &Simulated::Open {
        ref counts,
        incident,
        ..
    } = run
    else {
        return None;
    };
    let failed = incident.map_or_else(
        || counts.arrivals.saturating_sub(counts.succeeded),
        |incident| incident.baseline_failures,
    );
    (counts.arrivals > 0).then(|| f64::from(failed) / f64::from(counts.arrivals))
}

/// `fault` だけを 1 回起こす場面のうち、いちばん悪い損失。そのような場面がなければ、分からない。
fn loss_of<'a>(runs: impl Iterator<Item = Run<'a>>, fault: Fault) -> Loss {
    runs.filter(|(scenario, _, _)| matches!(scenario.faults(), [only] if only.fault() == fault))
        .map(|(_, run, unsteady)| match run {
            // 障害のあとに残る構成が、長く続くと満たせない。失敗は収まらない。
            _ if unsteady.is_some() => Loss::Unbounded,
            Simulated::Open {
                counts,
                incident: Some(incident),
                ..
            } if counts.arrivals > 0 => match incident.recovery {
                Recovery::Recovered { extra_failures, .. } => Loss::Items(extra_failures),
                Recovery::DoesNotRecover => Loss::Unbounded,
                Recovery::CutShort | Recovery::FaultNotReached => Loss::Unknown,
            },
            _ => Loss::Unknown,
        })
        .max()
        .unwrap_or(Loss::Unknown)
}

/// 障害なしの実行が予算を超えていれば、回復したかどうかは読まない。
/// 両方が同じだけ失敗し続けていても、シミュレーターは回復と答えるからである (ADR-0026)。
fn allowance(
    incident: Incident,
    arrivals: u32,
    observed_seconds: u32,
    budget: Budget,
) -> IncidentAllowance {
    let failed = incident.baseline_failures;
    if budget.exceeded_by(failed, arrivals) {
        return IncidentAllowance::BaselineOverBudget { failed, arrivals };
    }
    match incident.recovery {
        Recovery::FaultNotReached => IncidentAllowance::FaultNotReached { observed_seconds },
        Recovery::DoesNotRecover => IncidentAllowance::DoesNotRecover { observed_seconds },
        Recovery::CutShort => IncidentAllowance::CutShort { observed_seconds },
        Recovery::Recovered {
            extra_failures: 0, ..
        } => IncidentAllowance::Unlimited,
        Recovery::Recovered {
            after,
            extra_failures,
        } => {
            // 障害がなくても失敗する分は、期間を通して予算を使い続ける。
            let baseline = budget.arrivals_in_window * f64::from(failed) / f64::from(arrivals);
            IncidentAllowance::AtMost {
                times: floor((budget.items() - baseline) / f64::from(extra_failures)),
                lost: extra_failures,
                recovered_after: after,
            }
        }
    }
}

/// `number` 以下で最大の `u32`。負の数は 0 に、`u32` を超える数は `u32::MAX` にする。
fn floor(number: f64) -> u32 {
    // `f64` を `u32` に直す手段は `as` しかない。上の桁から決める。
    (0..u32::BITS).rev().fold(0, |floor, bit| {
        let next = floor + (1 << bit);
        if f64::from(next) <= number {
            next
        } else {
            floor
        }
    })
}
