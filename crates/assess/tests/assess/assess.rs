use slo_assess::{Finding, IncidentAllowance, Limits, Observed, assess};
use slo_model::unvalidated as raw;
use slo_model::{Fault, Load};

use crate::setup::{failing, is_availability, observed, validated};

/// 30 日の 99.95%。200 req/s なら、バジェットは 259,200 requests (`docs/design.md`)。
const AVAILABILITY: raw::Slo = raw::Slo::Availability {
    objective: 0.9995,
    window: 2_592_000.0,
};

/// 既定の Web に、60 秒に障害が 1 つ起きる場面を 1 つ書いて、seed 1 で走らせる。
fn allowance(mut spec: raw::Spec, load: Load, fault: Fault) -> IncidentAllowance {
    spec.slos = vec![AVAILABILITY];
    spec.scenarios = vec![failing(load, fault, 60.0)];
    let spec = validated(&spec);
    let findings = assess(&spec, 1, Limits::browser(&spec));
    let finding = slo(&findings);
    match observed(finding)[..] {
        [Observed::Incident(allowance)] => allowance,
        _ => panic!("障害の場面が 1 つ: {finding:?}"),
    }
}

fn slo(findings: &[Finding]) -> &Finding {
    findings
        .iter()
        .find(|finding| is_availability(finding.requirement))
        .expect("Availability の所見がある")
}

/// `docs/design.md` の「Availability SLO の答え方」の表。回数と損失は seed で変わる。
/// 損失の幅は、表の「5 seeds で 45,235 から 53,878」と、プロトタイプの retry なしの平均 10,346 の前後 5%。
mod 設計の_availability_の表の5場面を4通りの答えに分ける {
    use slo_assess::IncidentAllowance;
    use slo_model::Load;
    use slo_model::unvalidated as raw;

    use super::allowance;
    use crate::setup::{CRASH, STORE, web};

    #[test]
    fn 同値分割_db_failover_30秒_なら_約4万8千件を失い5回まで() {
        let IncidentAllowance::AtMost {
            times,
            lost,
            recovered_after,
        } = allowance(web(), Load::Normal, STORE)
        else {
            panic!("回数で答える");
        };
        assert_eq!(times, 5);
        assert!((45_235..=53_878).contains(&lost), "{lost}");
        assert!((228.0..=272.0).contains(&recovered_after.get()));
    }

    #[test]
    fn 同値分割_app_1台停止_なら_何回でも() {
        assert_eq!(
            allowance(web(), Load::Normal, CRASH),
            IncidentAllowance::Unlimited
        );
    }

    #[test]
    fn 同値分割_retry_3回の_db_failover_30秒_なら_600秒たっても回復しない() {
        let mut spec = web();
        spec.stage.delivery.max_attempts = 3.0;
        assert_eq!(
            allowance(spec, Load::Normal, STORE),
            IncidentAllowance::DoesNotRecover {
                observed_seconds: 600
            }
        );
    }

    /// 処理能力は 450 req/s。表は「障害なしの 240 秒の観測で 95% が失敗」と書く。
    #[test]
    fn 同値分割_ピーク500件毎秒で_app_1台停止_なら_障害なしで9割以上が失敗して予算を超える() {
        let mut spec = web();
        spec.workload = raw::Workload::Open {
            normal: 200.0,
            peak: 500.0,
        };
        let IncidentAllowance::BaselineOverBudget { failed, arrivals } =
            allowance(spec, Load::Peak, CRASH)
        else {
            panic!("障害なしで予算を超える");
        };
        let share = f64::from(failed) / f64::from(arrivals);
        assert!((0.90..0.99).contains(&share), "{share}");
    }

    /// 表は 24 回と書く。259,200 を平均の損失 10,346 で割ると 25 で、seed によって 24 か 25 になる。
    #[test]
    fn 同値分割_retry_なしの_db_failover_30秒_なら_約1万件を失い24回か25回まで() {
        let mut spec = web();
        spec.stage.delivery.max_attempts = 1.0;
        let IncidentAllowance::AtMost {
            times,
            lost,
            recovered_after,
        } = allowance(spec, Load::Normal, STORE)
        else {
            panic!("回数で答える");
        };
        assert!((24..=25).contains(&times), "{times}");
        assert!((9_829..=10_863).contains(&lost), "{lost}");
        assert!((48.0..=58.0).contains(&recovered_after.get()));
    }
}

mod 構造の検査が通っても時間の設定で失う構成を仮定の破れと_completion_で示す {
    use slo_assess::{
        Assumption, AssumptionKind, Limits, Observed, Requirement, Tested, Verdict, assess,
    };
    use slo_model::Load;
    use slo_model::unvalidated as raw;
    use slo_sim::Completion;

    use crate::setup::{backlog, finish, observed, requirement, scene, validated};

    /// `docs/design.md` の「敵対レビューで直したこと」の系統 2。Item の処理に約 3 時間かかり、
    /// visibility timeout は 120 秒。checker は Holds、仮定が 4 回 Broken、Completion は NotMet。
    #[test]
    fn 同値分割_処理時間より短い_visibility_timeout_なら_構造は_met_のまま仮定が4回破れて_completion_は_not_met()
     {
        let mut spec = backlog(2);
        spec.workload = raw::Workload::Backlog {
            items: 2.0,
            start: 1_800.0,
        };
        spec.stage.delivery = raw::Delivery {
            max_attempts: 2.0,
            redelivery: raw::Redelivery::Visibility { timeout: 120.0 },
            ack: raw::AckOrder::AfterEffect { effect_at: 0.0 },
        };
        spec.stage.pool = raw::Pool {
            replicas: 2.0,
            concurrency: 2.0,
            service: raw::ServiceTime::Fixed(1_000_000.0 / 3.0 / 30.0),
        };
        spec.faults.store_failures = 0.0;
        spec.slos = vec![raw::Slo::Completion {
            deadline: 21_600.0,
            on_time: None,
        }];
        spec.scenarios = vec![scene(Load::Backlog)];
        let spec = validated(&spec);
        let findings = assess(&spec, 1, Limits::browser(&spec));

        let structure = requirement(&findings, Requirement::AlwaysCompletable);
        assert_eq!(structure.verdict, Verdict::Met);
        assert_eq!(
            structure.assumptions,
            [Assumption {
                kind: AssumptionKind::TimelyTimeouts,
                tested: Tested::Broken {
                    times: 4,
                    scenario: 0
                },
            }]
        );
        let completion = requirement(&findings, Requirement::Slo(spec.slos()[0]));
        assert_eq!(completion.verdict, Verdict::NotMet);
        assert_eq!(observed(completion), [finish(Completion::Never)]);
    }

    /// `docs/design.md` の batch の表。1,000 Item を 3 台で処理し、06:00 が期限。
    /// 停止の時刻を 8 通り試した最悪は、始めに止まる 5 時間 07 分で、期限に間に合う (ADR-0054)。
    #[test]
    fn 同値分割_既定の_batch_で停止の_sweep_なら_最悪でも5時間07分で_completion_は_met() {
        let mut spec = backlog(1_000);
        spec.workload = raw::Workload::Backlog {
            items: 1_000.0,
            start: 1_800.0,
        };
        spec.stage.delivery = raw::Delivery {
            max_attempts: 5.0,
            redelivery: raw::Redelivery::Visibility { timeout: 120.0 },
            ack: raw::AckOrder::AfterEffect { effect_at: 0.0 },
        };
        spec.stage.pool = raw::Pool {
            replicas: 3.0,
            concurrency: 1.0,
            service: raw::ServiceTime::Fixed(1_000.0 / 30.0),
        };
        spec.stage.store.idempotent_effect = true;
        spec.faults.store_failures = 0.0;
        spec.slos = vec![raw::Slo::Completion {
            deadline: 21_600.0,
            on_time: None,
        }];
        let sweep = raw::TimedFault {
            fault: slo_model::Fault::ProcessorCrash,
            at: raw::FaultTime::Sweep { points: 8.0 },
        };
        spec.scenarios = vec![
            scene(Load::Backlog),
            raw::Scenario {
                load: Load::Backlog,
                faults: vec![sweep],
            },
        ];
        let spec = validated(&spec);
        let findings = assess(&spec, 1, Limits::browser(&spec));
        let completion = requirement(&findings, Requirement::Slo(spec.slos()[0]));
        assert_eq!(completion.verdict, Verdict::Met);
        let [
            Observed::Completion {
                completion: Completion::At(healthy),
                worst_fault_times: no_sweep,
            },
            Observed::Completion {
                completion: Completion::At(worst),
                worst_fault_times: worst_at,
            },
        ] = &observed(completion)[..]
        else {
            panic!("2 つの場面が終わる: {completion:?}");
        };
        let (healthy, worst) = (*healthy, *worst);
        let hours_minutes = |time: slo_model::Seconds| {
            let minutes = time.get() / 60.0;
            ((minutes / 60.0).floor(), (minutes % 60.0).floor())
        };
        assert_eq!(hours_minutes(healthy), (3.0, 35.0));
        assert_eq!(hours_minutes(worst), (5.0, 7.0));
        // 障害のない場面に `Sweep` はない。checkpoint があるので、早く止まるほど遅くなる。
        // いちばん遅いのは、1 つ目に試す、実行の始めの時刻である。
        assert_eq!(no_sweep, &[]);
        let [worst_at] = worst_at[..] else {
            panic!("Sweep は 1 つ: {worst_at:?}");
        };
        assert!((worst_at.get() - 1_800.0).abs() < 1e-6, "{worst_at:?}");
    }
}

mod 失敗した_item_も母集団に入れて_latency_を判定する {
    use slo_assess::{Limits, Observed, Requirement, Verdict, assess};
    use slo_model::Load;
    use slo_model::unvalidated as raw;
    use slo_sim::RunLimit;

    use crate::setup::{observed, requirement, scene, validated, web};

    /// `docs/design.md` の「敵対レビューで直したこと」の系統 6。timeout 0.1 秒、500 req/s の過負荷を 20 秒。
    /// 成功率は約 1.2% で、300 ms 以内も全体の約 1.2%。プロトタイプの seed 1 から 10 は 0.9% から 1.7%。
    ///
    /// 設計は、始めに App を 1 台止めて 2 台にしている。障害の場面は判定に使わないので (ADR-0030)、
    /// ここでは始めから 2 台にして、障害のない場面として走らせる。
    #[test]
    fn 同値分割_成功率が約1パーセントの過負荷_なら_閾値以内も約1パーセントで_not_met() {
        let mut spec = web();
        spec.stage.delivery.redelivery = raw::Redelivery::ClientRetry { timeout: 0.1 };
        spec.stage.pool.replicas = 2.0;
        spec.workload = raw::Workload::Open {
            normal: 500.0,
            peak: 500.0,
        };
        spec.slos = vec![raw::Slo::Latency {
            threshold: 0.3,
            objective: 0.99,
        }];
        spec.scenarios = vec![scene(Load::Normal)];
        let spec = validated(&spec);
        let limits = Limits {
            run: RunLimit::try_new(20, 12_500).expect("OPEN 以下"),
            ..Limits::browser(&spec)
        };
        let findings = assess(&spec, 1, limits);
        let latency = requirement(&findings, Requirement::Slo(spec.slos()[0]));
        assert_eq!(latency.verdict, Verdict::NotMet);
        let [
            Observed::Within {
                succeeded,
                arrivals,
            },
        ] = observed(latency)[..]
        else {
            panic!("場面は 1 つ: {latency:?}");
        };
        let share = f64::from(succeeded) / f64::from(arrivals);
        assert!((0.003..0.03).contains(&share), "{share}");
    }
}

mod 渡した上限と_seed_で検査器とシミュレーターを走らせる {
    use slo_assess::{Limits, Requirement, Verdict, assess, findings};
    use slo_check::{ITEMS, StateLimit, check};
    use slo_model::Load;
    use slo_model::unvalidated as raw;
    use slo_sim::{RunLimit, simulate};

    use super::AVAILABILITY;
    use crate::setup::{STORE, failing, requirement, scene, validated, web};

    fn spec() -> slo_model::Spec {
        let mut spec = web();
        spec.workload = raw::Workload::Open {
            normal: 20.0,
            peak: 45.0,
        };
        spec.stage.pool.concurrency = 1.0;
        spec.stage.pool.service = raw::ServiceTime::Exponential { mean: 0.06 };
        spec.slos = vec![AVAILABILITY];
        spec.scenarios = vec![scene(Load::Normal), failing(Load::Peak, STORE, 60.0)];
        validated(&spec)
    }

    /// 既定の Web は 222 状態と 54 状態 (Store の障害 1 回を含む)。処理役の番号の付け替えで移り合う状態は、1 つと数える (ADR-0045)。
    /// まとめる前は、処理役 3 台で 828 状態と 189 状態だった (ADR-0025)。
    #[test]
    fn 境界値_状態の上限が221と222_なら_安全性は_undetermined_と_met() {
        for (states, verdict) in [(221, Verdict::Undetermined), (222, Verdict::Met)] {
            let spec = spec();
            let limits = Limits {
                states: StateLimit(states),
                ..Limits::browser(&spec)
            };
            let findings = assess(&spec, 1, limits);
            for safety in [Requirement::NoDuplicateEffect, Requirement::NoLostAckedWork] {
                assert_eq!(requirement(&findings, safety).verdict, verdict, "{states}");
            }
            let structure = requirement(&findings, Requirement::AlwaysCompletable);
            assert_eq!(structure.verdict, Verdict::Met);
        }
    }

    #[test]
    fn 同値分割_seed_が1と2で実行の上限が300秒と100秒_なら_同じ引数で調べて走らせた結果から作る所見と等しい()
     {
        let spec = spec();
        let short = RunLimit::try_new(100, 10_000).expect("OPEN 以下");
        let long = RunLimit::try_new(300, 30_000).expect("OPEN 以下");
        let mut all = Vec::new();
        for (seed, run) in [(1, long), (2, long), (1, short)] {
            let states = StateLimit(100_000);
            let checked = check(&spec.stage(), spec.faults(), ITEMS, states);
            let expected = findings(&spec, &checked, &simulate(&spec, seed, run));
            assert_eq!(assess(&spec, seed, Limits { states, run }), expected);
            all.push(expected);
        }
        assert_ne!(all[0], all[1]);
        assert_ne!(all[0], all[2]);
    }

    /// 仕事量は構成で変わる (ADR-0038)。シミュレーターは、届ける回数で重くなる。
    /// 検査器の上限は、台数によらない。処理役の番号の付け替えをまとめるからである (ADR-0045)。
    #[test]
    fn デシジョンテーブル_処理役が5台と1000台で届ける回数が2回と10回_なら_状態はどれも10万で到着は30万件と6万件()
     {
        let limits = |replicas: f64, max_attempts: f64| {
            let mut spec = web();
            spec.stage.pool.replicas = replicas;
            spec.stage.delivery.max_attempts = max_attempts;
            let limits = Limits::browser(&validated(&spec));
            (limits.states, limits.run.seconds(), limits.run.arrivals())
        };
        assert_eq!(limits(5.0, 2.0), (StateLimit(100_000), 600, 300_000));
        assert_eq!(limits(1_000.0, 2.0), (StateLimit(100_000), 600, 300_000));
        assert_eq!(limits(5.0, 10.0), (StateLimit(100_000), 600, 60_000));
    }
}

mod simulator_が安全性の違反を観測した構成は_checker_でも違反になる {
    use proptest::prelude::*;
    use slo_assess::{Limits, Requirement, Verdict, assess};
    use slo_model::Load;
    use slo_model::unvalidated as raw;
    use slo_sim::{Simulated, simulate};

    use crate::setup::{CRASH, STORE, backlog, config, requirement, validated};

    fn at(fault: slo_model::Fault, time: f64) -> raw::TimedFault {
        let at = raw::FaultTime::At(time);
        raw::TimedFault { fault, at }
    }

    /// 重複と欠損の件数を、場面をまたいで足す。
    fn violations(spec: &slo_model::Spec) -> (u32, u32) {
        simulate(spec, 1, Limits::browser(spec).run)
            .iter()
            .map(|run| {
                let (Simulated::Open { counts, .. } | Simulated::Backlog { counts, .. }) = run;
                (counts.duplicates, counts.lost)
            })
            .fold((0, 0), |sum, run| (sum.0 + run.0, sum.1 + run.1))
    }

    fn verdicts(spec: &slo_model::Spec) -> (Verdict, Verdict) {
        let findings = assess(spec, 1, Limits::browser(spec));
        (
            requirement(&findings, Requirement::NoDuplicateEffect).verdict,
            requirement(&findings, Requirement::NoLostAckedWork).verdict,
        )
    }

    /// 性質テストが空振りでないことを確かめる。冪等なしで、effect と ack のあいだに処理役が止まる。
    #[test]
    fn 同値分割_冪等なしで_effect_のあとに停止_なら_simulator_が重複を数え所見は_not_met() {
        let mut spec = backlog(1);
        spec.stage.store.idempotent_effect = false;
        spec.scenarios = vec![raw::Scenario {
            load: Load::Backlog,
            faults: vec![at(CRASH, 1_075.0)],
        }];
        let spec = validated(&spec);
        assert_eq!(violations(&spec), (1, 0));
        assert_eq!(verdicts(&spec).0, Verdict::NotMet);
    }

    /// 同じく、effect の前に ack する構成で、ack のあとに処理役が止まる。
    #[test]
    fn 同値分割_effect_の前に_ack_して停止_なら_simulator_が欠損を数え所見は_not_met() {
        let mut spec = backlog(1);
        spec.stage.delivery.ack = raw::AckOrder::BeforeEffect;
        spec.scenarios = vec![raw::Scenario {
            load: Load::Backlog,
            faults: vec![at(CRASH, 1_075.0)],
        }];
        let spec = validated(&spec);
        assert_eq!(violations(&spec), (0, 1));
        assert_eq!(verdicts(&spec).1, Verdict::NotMet);
    }

    proptest! {
        #![proptest_config(config())]

        /// 検査器は Item 1 個で調べ、simulator は書かれた数の Item を走らせる。
        #[test]
        fn 性質_任意の小さい_batch_と上限以内の障害_なら_重複や欠損を数えた要求は_met_にならない(
            items in 1..=4_u32,
            replicas in 1..=2_u32,
            max_attempts in 1..=3_u32,
            visibility in prop_oneof![Just(50.0), Just(150.0)],
            ack in prop_oneof![
                Just(raw::AckOrder::BeforeEffect),
                Just(raw::AckOrder::AfterEffect { effect_at: 0.0 }),
                Just(raw::AckOrder::AfterEffect { effect_at: 0.5 }),
            ],
            nodes in prop_oneof![
                Just(raw::StoreNodes::Single),
                Just(raw::Replication::Sync).prop_map(standby),
                Just(raw::Replication::Async { lag: 20.0 }).prop_map(standby),
            ],
            idempotent in any::<bool>(),
            crashes in proptest::collection::vec(1_000.0..1_400.0_f64, 0..=2),
            store_failures in proptest::collection::vec(1_000.0..1_400.0_f64, 0..=2),
        ) {
            let mut spec = backlog(items);
            spec.stage.pool.replicas = replicas.into();
            spec.stage.delivery.max_attempts = max_attempts.into();
            spec.stage.delivery.redelivery = raw::Redelivery::Visibility { timeout: visibility };
            spec.stage.delivery.ack = ack;
            spec.stage.store = raw::Store { nodes, idempotent_effect: idempotent };
            spec.faults = raw::FaultBounds { processor_crashes: 2.0, store_failures: 2.0 };
            let faults = crashes.iter().map(|&time| at(CRASH, time));
            let faults = faults.chain(store_failures.iter().map(|&time| at(STORE, time)));
            spec.scenarios = vec![raw::Scenario { load: Load::Backlog, faults: faults.collect() }];
            let spec = validated(&spec);

            let (duplicates, lost) = violations(&spec);
            let (no_duplicate, no_lost) = verdicts(&spec);
            prop_assert!(duplicates == 0 || no_duplicate == Verdict::NotMet, "重複 {}", duplicates);
            prop_assert!(lost == 0 || no_lost == Verdict::NotMet, "欠損 {}", lost);
        }
    }

    fn standby(replication: raw::Replication) -> raw::StoreNodes {
        raw::StoreNodes::Standby {
            replication,
            failover: 30.0,
        }
    }
}

/// シミュレーターは、空の状態から 240 秒を観測する。負荷が処理能力に近いと、その長さでは失敗が見えない (ADR-0052)。
mod 観測では見えない過負荷を_待ち行列の式で満たさないと答える {
    use slo_assess::{Finding, Limits, Observed, Requirement, Unsteady, Verdict, assess};
    use slo_model::Load;
    use slo_model::unvalidated as raw;

    use crate::setup::{observed, scene, validated, web};

    /// 処理時間が平均 `mean` 秒の指数分布で、1 件ずつ処理する処理役が `replicas` 台。再送はしない。障害のない場面が 1 つ。
    fn queue(replicas: f64, mean: f64, rate: f64, timeout: f64, slos: Vec<raw::Slo>) -> raw::Spec {
        let mut spec = web();
        spec.stage.pool = raw::Pool {
            replicas,
            concurrency: 1.0,
            service: raw::ServiceTime::Exponential { mean },
        };
        spec.stage.delivery.max_attempts = 1.0;
        spec.stage.delivery.redelivery = raw::Redelivery::ClientRetry { timeout };
        spec.workload = raw::Workload::Open {
            normal: rate,
            peak: rate,
        };
        spec.faults.processor_crashes = 0.0;
        spec.slos = slos;
        spec.scenarios = vec![scene(Load::Normal)];
        spec
    }

    fn slo_findings(spec: &raw::Spec, seed: u32) -> Vec<Finding> {
        let spec = validated(spec);
        assess(&spec, seed, Limits::browser(&spec))
            .into_iter()
            .filter(|finding| matches!(finding.requirement, Requirement::Slo(_)))
            .collect()
    }

    /// 3 台が 1 件を平均 1 秒で処理し、毎秒 2.955 件が届く。利用率は 98.5%。client は 60 秒待つ。
    /// 定常では、6.84% が 60 秒までに終わらず、30 秒以内に終わるのは 73.6% である。
    /// 240 秒の観測は、空の状態から始まるので、1 件も失敗しない。式がなければ、どちらも満たすと答えていた。
    #[test]
    fn 同値分割_利用率が_98_5_パーセントで_240_秒の観測では失敗しない構成_なら_availability_も_latency_も_not_met()
     {
        let slos = vec![
            raw::Slo::Availability {
                objective: 0.99,
                window: 2_592_000.0,
            },
            raw::Slo::Latency {
                threshold: 30.0,
                objective: 0.95,
            },
        ];
        let spec = queue(3.0, 1.0, 2.955, 60.0, slos);
        for seed in 1..=3 {
            let findings = slo_findings(&spec, seed);
            let [availability, latency] = &findings[..] else {
                panic!("SLO は 2 つ: {findings:?}");
            };
            let [Observed::Unsteady(Unsteady::TimesOut { share })] = observed(availability)[..]
            else {
                panic!("timeout までに終わらない割合で答える: {availability:?}");
            };
            assert!((0.068..0.069).contains(&share), "{share}");
            let [Observed::Unsteady(Unsteady::Slow { within })] = observed(latency)[..] else {
                panic!("割合の上限で答える: {latency:?}");
            };
            assert!((0.735..0.737).contains(&within), "{within}");
            assert_eq!(
                (availability.verdict, latency.verdict),
                (Verdict::NotMet, Verdict::NotMet),
                "{seed}"
            );
        }
    }

    /// 処理時間が固定の構成の下限が、シミュレーターの観測を超えないことを、すぐに定常になる構成で確かめる (ADR-0061)。
    /// 2 台が 1 件をちょうど 0.1 秒で処理し、毎秒 16 件が届く。client は 0.3 秒待つ。
    /// 下限は、枠からあふれた件数が 6 以上である確率の下限で、5.63%。観測は 12% から 21% である。
    /// timeout が処理時間の 3 倍しかないので、下限は観測の 3 分の 1 ほどになる。処理 2 回ぶんの余裕を見ているからである。
    #[test]
    fn 同値分割_処理時間が固定ですぐに定常になる構成を_seed_1_から_5_なら_観測の失敗の割合が下限以上()
     {
        let bound = 0.056_303_063_683_016_49;
        let slo = raw::Slo::Availability {
            objective: 0.5,
            window: 2_592_000.0,
        };
        let mut spec = queue(2.0, 0.1, 16.0, 0.3, vec![slo]);
        spec.stage.pool.service = raw::ServiceTime::Fixed(0.1);
        for seed in 1..=5 {
            let findings = slo_findings(&spec, seed);
            let [Observed::Steady { failed, arrivals }] = observed(&findings[0])[..] else {
                panic!("観測で答える: {findings:?}");
            };
            let share = f64::from(failed) / f64::from(arrivals);
            assert!((bound..0.3).contains(&share), "{seed}: {share}");
        }
    }

    /// 式の値と、シミュレーターの観測が合うことを、すぐに定常になる構成で確かめる。
    /// 2 台が 1 件を平均 0.1 秒で処理し、毎秒 15 件が届く。待つ確率は 9/14。client は 0.3 秒待つ。
    /// 0.3 秒までに終わらない割合は (5/14) e^(−3) + (9/14) (2 e^(−1.5) − e^(−3)) で、約 27.3%。
    /// 予算を 50% にして、式が何も言わないようにし、観測の割合を読む。
    #[test]
    fn 同値分割_すぐに定常になる構成を_seed_1_から_5_なら_観測の失敗の割合が式の値の前後_4_ポイントに入る()
     {
        // e^(−1.5) と e^(−3)。
        let (e_1_5, e_3) = (0.223_130_160_148_429_82, 0.049_787_068_367_863_944);
        let formula = 5.0 / 14.0 * e_3 + 9.0 / 14.0 * (2.0 * e_1_5 - e_3);
        assert!((0.272..0.274).contains(&formula));
        let slo = raw::Slo::Availability {
            objective: 0.5,
            window: 2_592_000.0,
        };
        let spec = queue(2.0, 0.1, 15.0, 0.3, vec![slo]);
        for seed in 1..=5 {
            let findings = slo_findings(&spec, seed);
            let [Observed::Steady { failed, arrivals }] = observed(&findings[0])[..] else {
                panic!("観測で答える: {findings:?}");
            };
            let share = f64::from(failed) / f64::from(arrivals);
            assert!((share - formula).abs() < 0.04, "{seed}: {share}");
        }
    }
}
