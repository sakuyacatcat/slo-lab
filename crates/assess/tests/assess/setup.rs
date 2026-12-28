use proptest::test_runner::{Config, RngSeed};
use slo_assess::{Basis, Estimate, Evidence, Finding, Observed, Requirement, Verdict, findings};
use slo_check::{CheckOutcome, CheckOutcomes};
use slo_model::unvalidated as raw;
use slo_model::{Fault, Load, Seconds, Slo, Spec, validate};
use slo_sim::{Completion, Counts, Incident, Recovery, Simulated, Within};

pub const CRASH: Fault = Fault::ProcessorCrash;
pub const STORE: Fault = Fault::StoreFailure;

/// 環境変数 `PROPTEST_RNG_SEED` と `PROPTEST_CASES` は、この設定より優先される。
pub fn config() -> Config {
    Config {
        rng_seed: RngSeed::Fixed(20_261_225),
        failure_persistence: None,
        ..Config::default()
    }
}

/// 設計の既定の Web の構成。App 3 台、処理能力は 450 req/s、retry は 1 回、DB は同期複製。
/// SLO と場面は持たない。
pub fn web() -> raw::Spec {
    raw::Spec {
        peak_share: None,
        faults_per_year: None,
        stage: raw::Stage {
            delivery: raw::Delivery {
                max_attempts: 2.0,
                redelivery: raw::Redelivery::ClientRetry { timeout: 1.0 },
                ack: raw::AckOrder::AfterEffect { effect_at: 0.8 },
            },
            pool: raw::Pool {
                replicas: 3.0,
                concurrency: 3.0,
                service: raw::ServiceTime::Exponential { mean: 0.02 },
            },
            store: raw::Store {
                nodes: raw::StoreNodes::Standby {
                    replication: raw::Replication::Sync,
                    failover: 30.0,
                },
                idempotent_effect: true,
            },
        },
        workload: raw::Workload::Open {
            normal: 200.0,
            peak: 450.0,
        },
        slos: Vec::new(),
        faults: raw::FaultBounds {
            processor_crashes: 1.0,
            store_failures: 1.0,
        },
        scenarios: Vec::new(),
    }
}

/// 手で計算できる構成。どの数も 2 進で正確に表せる。
///
/// 処理役 3 台が 4 件ずつ、1 件を 0.5 秒で処理する。処理能力は毎秒 24 件。2 回まで届ける。
/// 通常は毎秒 2 件、ピークは毎秒 4 件。処理役は 1 台まで止まる。
pub fn exact() -> raw::Spec {
    let mut spec = web();
    spec.stage.pool = raw::Pool {
        replicas: 3.0,
        concurrency: 4.0,
        service: raw::ServiceTime::Fixed(0.5),
    };
    spec.workload = raw::Workload::Open {
        normal: 2.0,
        peak: 4.0,
    };
    spec
}

/// 手で計算できる batch。時刻 1,000 に始まり、1 件に 100 秒かかる。処理役は 2 台で、1 件ずつ処理する。
/// 処理開始から 150 秒で再送し、3 回まで届ける。
pub fn backlog(items: u32) -> raw::Spec {
    let mut spec = web();
    spec.stage.delivery = raw::Delivery {
        max_attempts: 3.0,
        redelivery: raw::Redelivery::Visibility { timeout: 150.0 },
        ack: raw::AckOrder::AfterEffect { effect_at: 0.5 },
    };
    spec.stage.pool = raw::Pool {
        replicas: 2.0,
        concurrency: 1.0,
        service: raw::ServiceTime::Fixed(100.0),
    };
    spec.workload = raw::Workload::Backlog {
        items: items.into(),
        start: 1_000.0,
    };
    spec
}

pub fn validated(spec: &raw::Spec) -> Spec {
    validate(spec).expect("規則を満たす構成")
}

/// 障害のない場面。所見は場面の障害を読まないので、合成した結果と組むときはこれで足りる。
pub fn scene(load: Load) -> raw::Scenario {
    let faults = Vec::new();
    raw::Scenario { load, faults }
}

pub fn failing(load: Load, fault: Fault, time: f64) -> raw::Scenario {
    let at = raw::FaultTime::At(time);
    let faults = vec![raw::TimedFault { fault, at }];
    raw::Scenario { load, faults }
}

pub fn seconds(value: f64) -> Seconds {
    Seconds::try_new(value).expect("365 日以内")
}

pub fn holds(spec: &Spec) -> CheckOutcome {
    CheckOutcome::Holds {
        bounds: spec.faults(),
        states: 7,
    }
}

pub fn violated(spec: &Spec) -> CheckOutcome {
    CheckOutcome::Violated {
        bounds: spec.faults(),
        trace: Vec::new(),
    }
}

pub fn limit_reached(spec: &Spec) -> CheckOutcome {
    CheckOutcome::LimitReached {
        bounds: spec.faults(),
        states: 9,
    }
}

pub fn all_hold(spec: &Spec) -> CheckOutcomes {
    CheckOutcomes {
        no_duplicate_effect: holds(spec),
        no_lost_acked_work: holds(spec),
        always_completable: holds(spec),
    }
}

/// `arrivals` 件が到着し、`succeeded` 件が成功した。ほかの数は 0。
pub fn counts(arrivals: u32, succeeded: u32) -> Counts {
    Counts {
        arrivals,
        succeeded,
        gave_up: 0,
        pending: 0,
        duplicates: 0,
        lost: 0,
        within: Vec::new(),
        live_timeouts: 0,
    }
}

/// 閾値ごとの、閾値以内に成功した件数を足す。
pub fn within(mut counts: Counts, succeeded: &[u32]) -> Counts {
    counts.within = succeeded
        .iter()
        .map(|&succeeded| Within {
            threshold: seconds(0.25),
            succeeded,
        })
        .collect();
    counts
}

pub fn live_timeouts(times: u32) -> Simulated {
    let mut counts = counts(8, 8);
    counts.live_timeouts = times;
    open(counts, None)
}

/// 障害のない場面を 240 秒走らせた結果。
pub fn steady(arrivals: u32, succeeded: u32) -> Simulated {
    open(counts(arrivals, succeeded), None)
}

pub fn open(counts: Counts, incident: Option<Incident>) -> Simulated {
    Simulated::Open {
        observed_seconds: 240,
        counts,
        incident,
    }
}

/// 障害のある場面を 240 秒走らせた結果。`arrivals` 件のうち `baseline_failures` 件は、障害がなくても失敗する。
pub fn incident(arrivals: u32, baseline_failures: u32, recovery: Recovery) -> Simulated {
    let incident = Incident {
        baseline_failures,
        recovery,
    };
    open(counts(arrivals, 0), Some(incident))
}

/// 障害の `after` 秒後に回復し、それまでに `extra_failures` 件を余計に失った。
pub fn recovered(after: f64, extra_failures: u32) -> Recovery {
    Recovery::Recovered {
        after: seconds(after),
        extra_failures,
    }
}

pub fn finished(counts: Counts, completion: Completion) -> Simulated {
    Simulated::Backlog {
        counts,
        completion,
        worst_fault_times: Vec::new(),
        swept: Vec::new(),
    }
}

/// `Sweep` のない場面で読んだ完了。
pub fn finish(completion: Completion) -> Observed {
    Observed::Completion {
        completion,
        worst_fault_times: Vec::new(),
    }
}

/// `spec` に SLO を 1 つと、負荷が `runs` の順の場面を書き、どの性質も成り立つとして所見を作る。
pub fn findings_for(
    mut spec: raw::Spec,
    slo: raw::Slo,
    runs: &[(Load, Simulated)],
) -> Vec<Finding> {
    spec.slos = vec![slo];
    spec.scenarios = runs.iter().map(|(load, _)| scene(*load)).collect();
    let spec = validated(&spec);
    let runs: Vec<_> = runs.iter().map(|(_, run)| run.clone()).collect();
    findings(&spec, &all_hold(&spec), &runs)
}

/// `findings_for` と同じ。場面は `scenarios` に書いたとおりにする。
pub fn findings_in(
    mut spec: raw::Spec,
    slo: raw::Slo,
    scenarios: Vec<raw::Scenario>,
    runs: &[Simulated],
) -> Vec<Finding> {
    spec.slos = vec![slo];
    spec.scenarios = scenarios;
    let spec = validated(&spec);
    findings(&spec, &all_hold(&spec), runs)
}

/// SLO の所見。`findings_for` の結果では 1 つだけある。
pub fn slo_finding(findings: Vec<Finding>) -> Finding {
    let mut slos = findings
        .into_iter()
        .filter(|finding| matches!(finding.requirement, Requirement::Slo(_)));
    let finding = slos.next().expect("SLO の所見がある");
    assert_eq!(slos.next(), None);
    finding
}

pub fn requirement(findings: &[Finding], requirement: Requirement) -> &Finding {
    findings
        .iter()
        .find(|finding| finding.requirement == requirement)
        .expect("この要求の所見がある")
}

/// 場面ごとの観測と判定を、場面の順に並べる。判定に使わない場面は `None`。
///
/// 場面があれば、所見の判定が、場面の判定のうちいちばん悪いものであることも確かめる。
/// 判定に使う場面が 1 つもなければ、所見は `Verdict::Undetermined` である。
pub fn scenes(finding: &Finding) -> Vec<(Observed, Option<Verdict>)> {
    let mut scenarios = 0..;
    let scenes: Vec<_> = finding
        .evidence
        .iter()
        .filter_map(|evidence| match evidence {
            Evidence::Simulated {
                scenario,
                observed,
                verdict,
            } => {
                assert_eq!(Some(*scenario), scenarios.next());
                Some((observed.clone(), *verdict))
            }
            Evidence::Computed { .. } | Evidence::Checked(_) | Evidence::Estimated { .. } => None,
        })
        .collect();
    if !scenes.is_empty() {
        let worst = scenes.iter().filter_map(|&(_, verdict)| verdict).max();
        let worst = worst.unwrap_or(Verdict::Undetermined);
        // 頻度からの見積もりがあれば、その判定も所見の判定に入る。
        let worst = estimates(finding)
            .into_iter()
            .map(|(_, _, verdict)| verdict)
            .fold(worst, Verdict::max);
        assert_eq!(finding.verdict, worst, "{finding:?}");
    }
    scenes
}

/// 障害の頻度からの見積もりを、根拠に並んだ順に返す。
pub fn estimates(finding: &Finding) -> Vec<(Basis, Estimate, Verdict)> {
    finding
        .evidence
        .iter()
        .filter_map(|evidence| match *evidence {
            Evidence::Estimated {
                basis,
                estimate,
                verdict,
            } => Some((basis, estimate, verdict)),
            _ => None,
        })
        .collect()
}

/// 通常の負荷がずっと続くとした見積もり。
pub const NORMAL: Basis = Basis::Load(Load::Normal);
/// ピークの負荷がずっと続くとした見積もり。
pub const PEAK: Basis = Basis::Load(Load::Peak);
/// batch の 1 回の実行の見積もり。
pub const RUN: Basis = Basis::Load(Load::Backlog);

pub fn observed(finding: &Finding) -> Vec<Observed> {
    let scenes = scenes(finding);
    scenes.into_iter().map(|(observed, _)| observed).collect()
}

pub fn scene_verdicts(finding: &Finding) -> Vec<Option<Verdict>> {
    let scenes = scenes(finding);
    scenes.into_iter().map(|(_, verdict)| verdict).collect()
}

pub fn is_availability(requirement: Requirement) -> bool {
    matches!(requirement, Requirement::Slo(Slo::Availability { .. }))
}
