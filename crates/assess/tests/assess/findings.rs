mod 三つの性質と処理能力と_slo_の順に所見を並べる {
    use slo_assess::{Requirement, findings};
    use slo_model::unvalidated as raw;
    use slo_model::{Load, Slo};
    use slo_sim::Completion;

    use crate::setup::{
        all_hold, backlog, counts, exact, finished, scene, seconds, steady, validated, within,
    };

    #[test]
    fn 同値分割_到着が続く構成に_latency_と_availability_なら_性質3つと処理能力と書いた順の_slo() {
        let mut spec = exact();
        spec.slos = vec![
            raw::Slo::Latency {
                threshold: 0.25,
                objective: 0.75,
            },
            raw::Slo::Availability {
                objective: 0.75,
                window: 1_000.0,
            },
        ];
        spec.scenarios = vec![scene(Load::Normal)];
        let spec = validated(&spec);
        let findings = findings(&spec, &all_hold(&spec), &[steady(8, 8)]);
        let requirements: Vec<_> = findings.iter().map(|finding| finding.requirement).collect();
        assert_eq!(
            requirements,
            [
                Requirement::NoDuplicateEffect,
                Requirement::NoLostAckedWork,
                Requirement::AlwaysCompletable,
                Requirement::Capacity,
                Requirement::Slo(spec.slos()[0]),
                Requirement::Slo(spec.slos()[1]),
            ]
        );
        assert!(matches!(spec.slos()[0], Slo::Latency { .. }));
    }

    #[test]
    fn 同値分割_開始時刻に全量がある構成に_completion_なら_処理能力の所見がない() {
        let mut spec = backlog(2);
        spec.slos = vec![raw::Slo::Completion {
            deadline: 2_000.0,
            on_time: None,
        }];
        spec.scenarios = vec![scene(Load::Backlog)];
        let spec = validated(&spec);
        let run = finished(within(counts(2, 2), &[]), Completion::At(seconds(1_100.0)));
        let findings = findings(&spec, &all_hold(&spec), &[run]);
        let requirements: Vec<_> = findings.iter().map(|finding| finding.requirement).collect();
        assert_eq!(
            requirements,
            [
                Requirement::NoDuplicateEffect,
                Requirement::NoLostAckedWork,
                Requirement::AlwaysCompletable,
                Requirement::Slo(spec.slos()[0]),
            ]
        );
    }
}

mod 検査器の結果を根拠にして性質の判定を決める {
    use slo_assess::{Evidence, NonEmpty, Requirement, Verdict, findings};
    use slo_check::CheckOutcomes;

    use crate::setup::{exact, holds, limit_reached, requirement, validated, violated};

    /// 調べ残しのある検査は、成り立つとも破れるとも言わない (ADR-0022)。
    #[test]
    fn デシジョンテーブル_holds_と_violated_と_limit_reached_の3通りの割り当て_なら_met_と_not_met_と_undetermined()
     {
        let spec = validated(&exact());
        let outcomes = [
            (holds(&spec), Verdict::Met),
            (violated(&spec), Verdict::NotMet),
            (limit_reached(&spec), Verdict::Undetermined),
        ];
        for shift in 0..3 {
            let [duplicate, lost, completable] =
                [0, 1, 2].map(|property| &outcomes[(property + shift) % 3]);
            let checked = CheckOutcomes {
                no_duplicate_effect: duplicate.0.clone(),
                no_lost_acked_work: lost.0.clone(),
                always_completable: completable.0.clone(),
            };
            let findings = findings(&spec, &checked, &[]);
            for (property, (outcome, verdict)) in [
                (Requirement::NoDuplicateEffect, duplicate),
                (Requirement::NoLostAckedWork, lost),
                (Requirement::AlwaysCompletable, completable),
            ] {
                let finding = requirement(&findings, property);
                assert_eq!(finding.verdict, *verdict, "{property:?}");
                assert_eq!(
                    finding.evidence,
                    NonEmpty::new(Evidence::Checked(outcome.clone()), Vec::new())
                );
            }
        }
    }
}

mod シミュレーターが数えた重複と欠損を場面ごとに見せ判定には使わない {
    use slo_assess::{Evidence, Observed, Requirement, Verdict, findings};
    use slo_check::CheckOutcomes;
    use slo_model::Load;
    use slo_sim::{Completion, Simulated};

    use crate::setup::{
        backlog, counts, finished, holds, limit_reached, requirement, scene, validated, violated,
    };

    fn run(duplicates: u32, lost: u32) -> Simulated {
        let mut counts = counts(4, 4);
        (counts.duplicates, counts.lost) = (duplicates, lost);
        finished(counts, Completion::Never)
    }

    fn counted(observed: [Observed; 2]) -> Vec<Evidence> {
        (0..)
            .zip(observed)
            .map(|(scenario, observed)| Evidence::Simulated {
                scenario,
                observed,
                verdict: None,
            })
            .collect()
    }

    /// 判定は検査器の結果だけで決める (ADR-0035)。件数が 0 でも 1 以上でも、判定は変わらない。
    #[test]
    fn デシジョンテーブル_検査器の3通りの結果と重複0件3件と欠損2件0件の場面_なら_判定は検査器のまま件数が場面の順に並ぶ()
     {
        let mut spec = backlog(4);
        spec.scenarios = vec![scene(Load::Backlog), scene(Load::Backlog)];
        let spec = validated(&spec);
        for (outcome, verdict) in [
            (holds(&spec), Verdict::Met),
            (violated(&spec), Verdict::NotMet),
            (limit_reached(&spec), Verdict::Undetermined),
        ] {
            let checked = CheckOutcomes {
                no_duplicate_effect: outcome.clone(),
                no_lost_acked_work: outcome.clone(),
                always_completable: outcome.clone(),
            };
            let findings = findings(&spec, &checked, &[run(0, 2), run(3, 0)]);
            for (property, observed) in [
                (
                    Requirement::NoDuplicateEffect,
                    [Observed::Duplicates(0), Observed::Duplicates(3)],
                ),
                (
                    Requirement::NoLostAckedWork,
                    [Observed::Lost(2), Observed::Lost(0)],
                ),
            ] {
                let finding = requirement(&findings, property);
                assert_eq!(finding.verdict, verdict, "{property:?}");
                let evidence: Vec<_> = finding.evidence.iter().cloned().collect();
                let expected = [vec![Evidence::Checked(outcome.clone())], counted(observed)];
                assert_eq!(evidence, expected.concat(), "{property:?}");
            }
            // 完了できるかは、件数では見せない。仮定の破れで見せる。
            let completable = requirement(&findings, Requirement::AlwaysCompletable);
            assert_eq!(completable.evidence.iter().count(), 1);
        }
    }
}

mod timeout_が生きた_attempt_に起きた場面を_always_completable_の仮定に並べる {
    use slo_assess::{Assumption, AssumptionKind, Requirement, Tested, Verdict, findings};
    use slo_model::Load;
    use slo_sim::Simulated;

    use crate::setup::{all_hold, exact, live_timeouts, requirement, scene, validated};

    fn tested(runs: &[Simulated]) -> Vec<Tested> {
        let mut spec = exact();
        spec.scenarios = runs.iter().map(|_| scene(Load::Normal)).collect();
        let spec = validated(&spec);
        let findings = findings(&spec, &all_hold(&spec), runs);
        for safety in [Requirement::NoDuplicateEffect, Requirement::NoLostAckedWork] {
            assert_eq!(requirement(&findings, safety).assumptions, []);
        }
        let finding = requirement(&findings, Requirement::AlwaysCompletable);
        // 仮定が破れても、検査器の判定は変えない。
        assert_eq!(finding.verdict, Verdict::Met);
        let kind = AssumptionKind::TimelyTimeouts;
        finding
            .assumptions
            .iter()
            .map(
                |&Assumption {
                     kind: actual,
                     tested,
                 }| {
                    assert_eq!(actual, kind);
                    tested
                },
            )
            .collect()
    }

    #[test]
    fn デシジョンテーブル_場面なしと_timeout_が0回の場面だけ_なら_not_tested_と_held_が1つ() {
        assert_eq!(tested(&[]), [Tested::NotTested]);
        assert_eq!(
            tested(&[live_timeouts(0), live_timeouts(0)]),
            [Tested::Held]
        );
    }

    #[test]
    fn 境界値_timeout_が0回と1回と5回の場面_なら_1回以上の場面だけを回数と添字つきで並べる() {
        let runs = [live_timeouts(1), live_timeouts(0), live_timeouts(5)];
        assert_eq!(
            tested(&runs),
            [
                Tested::Broken {
                    times: 1,
                    scenario: 0
                },
                Tested::Broken {
                    times: 5,
                    scenario: 2
                },
            ]
        );
    }
}

mod 処理役が止まったあとの処理能力がピークの負荷より大きいなら_capacity_を満たす {
    use slo_assess::{Evidence, Finding, NonEmpty, Quantity, Requirement, Verdict, findings};
    use slo_model::unvalidated as raw;

    use crate::setup::{all_hold, exact, requirement, validated, web};

    fn capacity(spec: &raw::Spec) -> (f64, Verdict) {
        let spec = validated(spec);
        let findings = findings(&spec, &all_hold(&spec), &[]);
        let finding = requirement(&findings, Requirement::Capacity);
        let Some(&Evidence::Computed { quantity, value }) = finding.evidence.iter().next() else {
            panic!("計算した値が根拠になる: {finding:?}");
        };
        let evidence = NonEmpty::new(Evidence::Computed { quantity, value }, Vec::new());
        assert_eq!(
            *finding,
            Finding {
                requirement: Requirement::Capacity,
                verdict: finding.verdict,
                evidence,
                assumptions: Vec::new(),
            }
        );
        assert_eq!(quantity, Quantity::CapacityAfterCrashes);
        (value, finding.verdict)
    }

    /// 3 台のうち 1 台が止まると、2 台が 4 件ずつ、1 件を 0.5 秒で処理する。毎秒 16 件。
    /// ピークが処理能力と同じでは、足りない。到着はばらつくので、待ち行列が伸び続ける (ADR-0052)。
    #[test]
    fn 境界値_ピークが毎秒15件半と16件_なら_met_と_not_met() {
        for (peak, verdict) in [(15.5, Verdict::Met), (16.0, Verdict::NotMet)] {
            let mut spec = exact();
            spec.workload = raw::Workload::Open { normal: 2.0, peak };
            assert_eq!(capacity(&spec), (16.0, verdict), "{peak}");
        }
    }

    /// `docs/concept.md` の「App 1 台停止時の処理能力 300 req/s」。ピークは毎秒 450 件。
    #[test]
    fn 同値分割_既定の_web_で処理時間が指数分布_なら_毎秒300件で_not_met() {
        let (value, verdict) = capacity(&web());
        assert!((value - 300.0).abs() < 1e-9, "{value}");
        assert_eq!(verdict, Verdict::NotMet);
    }

    #[test]
    fn 境界値_止まる回数が処理役の数とその1つ上_なら_毎秒0件で_not_met() {
        for crashes in [3.0, 4.0] {
            let mut spec = exact();
            spec.faults.processor_crashes = crashes;
            assert_eq!(capacity(&spec), (0.0, Verdict::NotMet), "{crashes}");
        }
    }

    /// 割り算が無限大になっても、JSON に書ける有限の数を返す。
    #[test]
    fn 境界値_処理時間が正の最小の数_なら_有限の最大の数で_met() {
        let mut spec = exact();
        spec.stage.pool.service = raw::ServiceTime::Exponential { mean: 5e-324 };
        assert_eq!(capacity(&spec), (f64::MAX, Verdict::Met));
    }
}

mod エラーバジェットと回復の余裕を構成から計算して_availability_の根拠にする {
    use slo_assess::{Evidence, Quantity};
    use slo_model::Load;
    use slo_model::unvalidated as raw;

    use crate::setup::{exact, findings_for, slo_finding, steady};

    const SLO: raw::Slo = raw::Slo::Availability {
        objective: 0.75,
        window: 1_000.0,
    };

    /// 1,000 秒の 25% は 250 秒。毎秒 2 件なら 2,000 件が到着し、500 件まで失敗してよい。毎秒 4 件なら 1,000 件。
    /// 処理能力は毎秒 24 件。全部が 2 回届くと毎秒 4 件と 8 件で、余裕は 20 件と 16 件。
    #[test]
    fn 同値分割_目標75パーセントで期間1000秒_なら_秒数と負荷ごとの件数と余裕が場面の前に並ぶ() {
        let finding = slo_finding(findings_for(exact(), SLO, &[(Load::Normal, steady(8, 8))]));
        let computed: Vec<_> = finding.evidence.iter().take(5).cloned().collect();
        let value = |quantity, value| Evidence::Computed { quantity, value };
        let (normal, peak) = (Load::Normal, Load::Peak);
        assert_eq!(
            computed,
            [
                value(Quantity::ErrorBudgetSeconds, 250.0),
                value(Quantity::ErrorBudgetItems { load: normal }, 500.0),
                value(Quantity::RecoveryMargin { load: normal }, 20.0),
                value(Quantity::ErrorBudgetItems { load: peak }, 1_000.0),
                value(Quantity::RecoveryMargin { load: peak }, 16.0),
            ]
        );
        assert_eq!(finding.evidence.iter().count(), 6);
        assert!(matches!(
            finding.evidence.iter().last(),
            Some(Evidence::Simulated { scenario: 0, .. })
        ));
    }

    /// `docs/design.md` の「200 req/s、30 日、99.95% のバジェットは 259,200 requests」と「21.60 分」。
    /// 「retry 2 回なら 450 − 400 = 50 件/秒」。0.9995 は 2 進で正確に表せないので、幅を持たせる。
    #[test]
    fn 同値分割_既定の_web_で30日の99_95パーセント_なら_21_6分と259200件と余裕50件() {
        let slo = raw::Slo::Availability {
            objective: 0.9995,
            window: 2_592_000.0,
        };
        let run = (Load::Normal, steady(8, 8));
        let finding = slo_finding(findings_for(crate::setup::web(), slo, &[run]));
        let values: Vec<_> = finding
            .evidence
            .iter()
            .filter_map(|evidence| match *evidence {
                Evidence::Computed { value, .. } => Some(value),
                _ => None,
            })
            .collect();
        let expected = [21.6 * 60.0, 259_200.0, 50.0, 583_200.0, -450.0];
        assert_eq!(values.len(), expected.len());
        for (value, expected) in values.iter().zip(expected) {
            assert!((value - expected).abs() < 1e-6, "{value} と {expected}");
        }
    }
}

mod 障害のない場面は失敗の割合がエラーバジェット以内かで判定する {
    use slo_assess::{Observed, Verdict};
    use slo_model::Load;
    use slo_model::unvalidated as raw;
    use slo_sim::{Completion, Simulated};

    use crate::setup::{counts, exact, findings_for, finished, observed, slo_finding, steady};

    fn judged(run: Simulated) -> (Vec<Observed>, Verdict) {
        let slo = raw::Slo::Availability {
            objective: 0.75,
            window: 1_000.0,
        };
        let finding = slo_finding(findings_for(exact(), slo, &[(Load::Normal, run)]));
        assert_eq!(finding.assumptions, []);
        (observed(&finding), finding.verdict)
    }

    /// 予算は 25%。8 件のうち 2 件まで。
    #[test]
    fn 境界値_8件のうち2件と3件が成功しない_なら_met_と_not_met() {
        for (succeeded, failed, verdict) in [(6, 2, Verdict::Met), (5, 3, Verdict::NotMet)] {
            let steady_run = Observed::Steady {
                failed,
                arrivals: 8,
            };
            assert_eq!(judged(steady(8, succeeded)), (vec![steady_run], verdict));
        }
    }

    #[test]
    fn 境界値_到着が0件_なら_測れなかったと答えて_undetermined() {
        assert_eq!(
            judged(steady(0, 0)),
            (vec![Observed::NotMeasured], Verdict::Undetermined)
        );
    }

    /// 検証を通った `Spec` では起きない組。満たすと言わない。
    #[test]
    fn 同値分割_全量が始めにある実行の結果_なら_測れなかったと答えて_undetermined() {
        let run = finished(counts(8, 8), Completion::Never);
        assert_eq!(
            judged(run),
            (vec![Observed::NotMeasured], Verdict::Undetermined)
        );
    }
}

mod 障害のある場面は期間に許容できる回数で答える {
    use slo_assess::{IncidentAllowance, Observed, Verdict};
    use slo_model::Load;
    use slo_model::unvalidated as raw;
    use slo_sim::{Recovery, Simulated};

    use crate::setup::{exact, findings_for, incident, observed, recovered, seconds, slo_finding};

    fn judged_at(objective: f64, window: f64, load: Load, run: Simulated) -> (Observed, Verdict) {
        let slo = raw::Slo::Availability { objective, window };
        let finding = slo_finding(findings_for(exact(), slo, &[(load, run)]));
        let [observed] = <[_; 1]>::try_from(observed(&finding)).expect("場面は 1 つ");
        (observed, finding.verdict)
    }

    /// 予算は 25%。通常の負荷では、1,000 秒に 2,000 件が到着し、500 件まで失敗してよい。
    fn judged(run: Simulated) -> (Observed, Verdict) {
        judged_at(0.75, 1_000.0, Load::Normal, run)
    }

    fn at_most(times: u32, lost: u32) -> Observed {
        Observed::Incident(IncidentAllowance::AtMost {
            times,
            lost,
            recovered_after: seconds(40.0),
        })
    }

    /// 障害がなくても予算を超える実行は、両方が同じだけ失敗していても「回復した」になる (ADR-0026)。
    /// 回復の結果を読む前に、障害なしの失敗を見る。8 件のうち 2 件までが予算。
    #[test]
    fn デシジョンテーブル_障害なしの失敗が3件で5通りの回復_なら_どれも障害なしで予算を超えると答えて_not_met()
     {
        for recovery in [
            recovered(40.0, 0),
            recovered(40.0, 100),
            Recovery::DoesNotRecover,
            Recovery::CutShort,
            Recovery::FaultNotReached,
        ] {
            let over = IncidentAllowance::BaselineOverBudget {
                failed: 3,
                arrivals: 8,
            };
            assert_eq!(
                judged(incident(8, 3, recovery)),
                (Observed::Incident(over), Verdict::NotMet),
                "{recovery:?}"
            );
        }
    }

    /// 回復を見届ける前に到着の上限で打ち切った場面は、回復しないとは言わず、判定しない (ADR-0038)。
    #[test]
    fn デシジョンテーブル_障害なしの失敗が予算ちょうどの2件で4通りの回復_なら_回復の結果ごとの答え()
    {
        let seconds = IncidentAllowance::DoesNotRecover {
            observed_seconds: 240,
        };
        let cut_short = IncidentAllowance::CutShort {
            observed_seconds: 240,
        };
        let unreached = IncidentAllowance::FaultNotReached {
            observed_seconds: 240,
        };
        for (recovery, allowance, verdict) in [
            (Recovery::DoesNotRecover, seconds, Verdict::NotMet),
            (Recovery::CutShort, cut_short, Verdict::Undetermined),
            (Recovery::FaultNotReached, unreached, Verdict::Undetermined),
            (
                recovered(40.0, 0),
                IncidentAllowance::Unlimited,
                Verdict::Met,
            ),
        ] {
            assert_eq!(
                judged(incident(8, 2, recovery)),
                (Observed::Incident(allowance), verdict),
                "{recovery:?}"
            );
        }
    }

    #[test]
    fn 境界値_到着が0件_なら_測れなかったと答えて_undetermined() {
        assert_eq!(
            judged(incident(0, 0, recovered(40.0, 0))),
            (Observed::NotMeasured, Verdict::Undetermined)
        );
    }

    /// 500 件の予算に、100 件の損失は 5 回、101 件は 4 回入る。
    #[test]
    fn 境界値_損失が100件と101件_なら_5回と4回まで() {
        for (lost, times) in [(100, 5), (101, 4)] {
            assert_eq!(
                judged(incident(8, 0, recovered(40.0, lost))),
                (at_most(times, lost), Verdict::Met),
                "{lost}"
            );
        }
    }

    #[test]
    fn 境界値_損失が予算ちょうどの500件と501件_なら_1回で_met_と0回で_not_met() {
        for (lost, times, verdict) in [(500, 1, Verdict::Met), (501, 0, Verdict::NotMet)] {
            assert_eq!(
                judged(incident(8, 0, recovered(40.0, lost))),
                (at_most(times, lost), verdict),
                "{lost}"
            );
        }
    }

    /// ピークは毎秒 4 件。1,000 秒に 4,000 件が到着し、1,000 件まで失敗してよい。
    #[test]
    fn 同値分割_ピークの場面で損失が100件_なら_ピークの到着率の予算で10回まで() {
        assert_eq!(
            judged_at(
                0.75,
                1_000.0,
                Load::Peak,
                incident(8, 0, recovered(40.0, 100))
            ),
            (at_most(10, 100), Verdict::Met)
        );
    }

    /// 16 件のうち 2 件が障害なしでも失敗するなら、期間の 2,000 件のうち 250 件が失敗する。残りの予算は 250 件。
    /// 4 件なら 500 件が失敗し、残りは 0 件。
    #[test]
    fn 同値分割_障害なしでも16件のうち2件と4件が失敗_なら_残りの予算に入る2回と0回まで() {
        for (baseline, times, verdict) in [(2, 2, Verdict::Met), (4, 0, Verdict::NotMet)] {
            assert_eq!(
                judged(incident(16, baseline, recovered(40.0, 125))),
                (at_most(times, 125), verdict),
                "{baseline}"
            );
        }
    }

    /// 毎秒 10,000 件が 365 日続くと 3,153 億件。目標が 0 なら全部が予算で、損失 1 件が入る回数は `u32` を超える。
    /// 処理役は 10,000 台にして、毎秒 80,000 件を処理できるようにする。
    #[test]
    fn 境界値_回数が_u32_の最大値を超える_なら_u32_の最大値まで() {
        let mut spec = exact();
        spec.stage.pool.replicas = 10_000.0;
        spec.workload = raw::Workload::Open {
            normal: 2.0,
            peak: 10_000.0,
        };
        let slo = raw::Slo::Availability {
            objective: 0.0,
            window: 31_536_000.0,
        };
        let run = (Load::Peak, incident(8, 0, recovered(40.0, 1)));
        let finding = slo_finding(findings_for(spec, slo, &[run]));
        assert_eq!(observed(&finding), [at_most(u32::MAX, 1)]);
    }
}

mod いちばん悪い場面の判定を_availability_の判定にする {
    use slo_assess::{Assumption, AssumptionKind, Tested, Verdict, findings};
    use slo_model::Load;
    use slo_model::unvalidated as raw;
    use slo_sim::{Recovery, Simulated};

    use crate::setup::{
        all_hold, exact, findings_for, incident, recovered, scene, scene_verdicts, slo_finding,
        steady, validated,
    };

    const SLO: raw::Slo = raw::Slo::Availability {
        objective: 0.75,
        window: 1_000.0,
    };

    fn finding(runs: Vec<Simulated>) -> slo_assess::Finding {
        let runs: Vec<_> = runs.into_iter().map(|run| (Load::Normal, run)).collect();
        slo_finding(findings_for(exact(), SLO, &runs))
    }

    #[test]
    fn デシジョンテーブル_met_と_undetermined_と_not_met_の場面の組_なら_場面ごとの判定を並べ悪いほうを採る()
     {
        let met = || steady(8, 8);
        let undetermined = || incident(8, 0, Recovery::FaultNotReached);
        let not_met = || steady(8, 0);
        let (m, u, n) = (Verdict::Met, Verdict::Undetermined, Verdict::NotMet);
        for (runs, scenes, verdict) in [
            (vec![met(), met()], vec![m, m], m),
            (vec![met(), undetermined()], vec![m, u], u),
            (vec![undetermined(), met()], vec![u, m], u),
            (vec![not_met(), undetermined(), met()], vec![n, u, m], n),
            (vec![met(), undetermined(), not_met()], vec![m, u, n], n),
        ] {
            let finding = finding(runs);
            let scenes: Vec<_> = scenes.into_iter().map(Some).collect();
            assert_eq!(scene_verdicts(&finding), scenes);
            assert_eq!(finding.verdict, verdict);
        }
    }

    /// 場面と結果の数が合わないのは、検証を通った `Spec` と simulator の組では起きない。満たすと言わない。
    #[test]
    fn 境界値_結果が0件_なら_計算した根拠だけで_undetermined() {
        let mut spec = exact();
        spec.slos = vec![SLO];
        spec.scenarios = vec![scene(Load::Normal)];
        let spec = validated(&spec);
        let finding = slo_finding(findings(&spec, &all_hold(&spec), &[]));
        assert_eq!(finding.verdict, Verdict::Undetermined);
        assert_eq!(finding.evidence.iter().count(), 5);
    }

    /// 回数は、障害と障害のあいだに構成が元に戻るものとして数える (`docs/design.md`)。
    #[test]
    fn デシジョンテーブル_回数で答えた場面の有無_なら_あるときだけ構成が戻る仮定を未検証として載せる()
     {
        let restored = Assumption {
            kind: AssumptionKind::RestoredBetweenIncidents,
            tested: Tested::NotTested,
        };
        let unlimited = || incident(8, 0, recovered(40.0, 0));
        let limited = || incident(8, 0, recovered(40.0, 100));
        assert_eq!(finding(vec![steady(8, 8), unlimited()]).assumptions, []);
        assert_eq!(
            finding(vec![unlimited(), limited(), limited()]).assumptions,
            [restored]
        );
    }
}

mod 障害の頻度が書いてあれば_期間の失敗を見積もって_availability_の判定に入れる {
    use slo_assess::{Assumption, AssumptionKind, Estimate, Finding, Tested, Verdict};
    use slo_model::Load;
    use slo_model::unvalidated as raw;
    use slo_sim::{Recovery, Simulated};

    use crate::setup::{
        CRASH, NORMAL, PEAK, STORE, estimates, exact, failing, findings_in, incident, recovered,
        scene, scene_verdicts, slo_finding, steady,
    };

    /// 予算は 25%。期間は 1,000 秒。通常は 2,000 件が到着し、500 件まで失敗してよい。ピークは 4,000 件と 1,000 件。
    const SLO: raw::Slo = raw::Slo::Availability {
        objective: 0.75,
        window: 1_000.0,
    };

    /// 1 年は 31,536,000 秒。1 年に 31,536 回起きる障害は、1,000 秒に 1 回起きる。
    const ONCE_A_WINDOW: f64 = 31_536.0;

    /// 停止が期間に `crashes` 回、Store の障害が期間に `store_failures` 回起きる頻度を書いた構成。
    fn finding(
        (crashes, store_failures): (f64, f64),
        scenarios: Vec<raw::Scenario>,
        runs: &[Simulated],
    ) -> Finding {
        let mut spec = exact();
        spec.faults_per_year = Some(raw::FaultsPerYear {
            processor_crashes: crashes * ONCE_A_WINDOW,
            store_failures: store_failures * ONCE_A_WINDOW,
        });
        slo_finding(findings_in(spec, SLO, scenarios, runs))
    }

    /// 通常の負荷の 3 場面。障害なし、60 秒に停止、60 秒に Store の障害。停止は `crash` 件、Store の障害は `store` 件を失う。
    fn normal(rates: (f64, f64), crash: Recovery, store: Recovery) -> Finding {
        finding(
            rates,
            vec![
                scene(Load::Normal),
                failing(Load::Normal, CRASH, 60.0),
                failing(Load::Normal, STORE, 60.0),
            ],
            &[steady(8, 8), incident(8, 0, crash), incident(8, 0, store)],
        )
    }

    fn expected(failures: f64, budget: f64, availability: f64) -> Estimate {
        Estimate::Expected {
            failures,
            budget,
            availability,
        }
    }

    #[test]
    fn 同値分割_頻度を書かない構成_なら_見積もりは出ない() {
        let finding = slo_finding(findings_in(
            exact(),
            SLO,
            vec![scene(Load::Normal), failing(Load::Normal, CRASH, 60.0)],
            &[steady(8, 8), incident(8, 0, recovered(40.0, 100))],
        ));
        assert_eq!(estimates(&finding), []);
        assert_eq!(finding.verdict, Verdict::Met);
    }

    /// 見込みの失敗は、回数と 1 回の損失の積の和。2 × 100 + 1 × 200 = 400 件。2,000 件のうち 400 件が失敗するので、80%。
    #[test]
    fn 同値分割_停止が期間に2回で100件_store_の障害が1回で200件_なら_400件を失う見込みで予算500件に入り_met()
     {
        let finding = normal((2.0, 1.0), recovered(40.0, 100), recovered(40.0, 200));
        assert_eq!(
            estimates(&finding),
            [(NORMAL, expected(400.0, 500.0, 0.8), Verdict::Met)]
        );
        assert_eq!(finding.verdict, Verdict::Met);
    }

    /// どの場面も、1 回なら予算に入る。足すと超える。場面の判定は満たすのままで、所見は満たさない。
    #[test]
    fn 境界値_見込みの失敗が予算ちょうどの500件と501件_なら_met_と_not_met_で場面の判定は変わらない()
     {
        for (store, failures, verdict) in
            [(300, 500.0, Verdict::Met), (301, 501.0, Verdict::NotMet)]
        {
            let finding = normal((2.0, 1.0), recovered(40.0, 100), recovered(40.0, store));
            let [(_, estimate, estimated)] =
                <[_; 1]>::try_from(estimates(&finding)).expect("見積もりは 1 つ");
            assert_eq!(
                estimate,
                expected(failures, 500.0, 1.0 - failures / 2_000.0),
                "{store}"
            );
            assert_eq!(estimated, verdict, "{store}");
            assert_eq!(finding.verdict, verdict, "{store}");
            assert_eq!(scene_verdicts(&finding), [Some(Verdict::Met); 3], "{store}");
        }
    }

    /// 小数の回数も、そのまま掛ける。期間に 0.5 回の障害が 200 件を失えば、見込みは 100 件。
    #[test]
    fn 同値分割_store_の障害が期間に0_5回で200件_なら_100件を失う見込み() {
        let finding = normal((0.0, 0.5), recovered(40.0, 100), recovered(40.0, 200));
        assert_eq!(
            estimates(&finding),
            [(NORMAL, expected(100.0, 500.0, 0.95), Verdict::Met)]
        );
    }

    /// 障害がなくても 8 件のうち 1 件が失敗する。期間では 2,000 件のうち 250 件。停止 2 回の 200 件と合わせて 450 件。
    #[test]
    fn 同値分割_障害なしでも8件のうち1件が失敗し停止が2回で100件_なら_450件を失う見込み() {
        let finding = finding(
            (2.0, 0.0),
            vec![scene(Load::Normal), failing(Load::Normal, CRASH, 60.0)],
            &[steady(8, 7), incident(8, 1, recovered(40.0, 100))],
        );
        assert_eq!(
            estimates(&finding),
            [(NORMAL, expected(450.0, 500.0, 0.775), Verdict::Met)]
        );
    }

    /// 障害がなくても失敗する割合は、その負荷の場面のうち、いちばん大きいものを使う。
    #[test]
    fn 同値分割_障害なしの失敗が場面ごとに8件のうち0件と2件_なら_2件のほうで数える() {
        let finding = finding(
            (0.0, 0.0),
            vec![scene(Load::Normal), failing(Load::Normal, CRASH, 60.0)],
            &[steady(8, 8), incident(8, 2, recovered(40.0, 0))],
        );
        assert_eq!(
            estimates(&finding),
            [(NORMAL, expected(500.0, 500.0, 0.75), Verdict::Met)]
        );
    }

    /// 何も到着しなかった実行からは、割合を読めない。0 で割らない。
    #[test]
    fn 境界値_到着が0件で障害なしの失敗が3件の場面と_8件のうち1件が失敗の場面_なら_8件のうち1件で数える()
     {
        let finding = finding(
            (0.0, 0.0),
            vec![failing(Load::Normal, CRASH, 60.0), scene(Load::Normal)],
            &[incident(0, 3, recovered(40.0, 0)), steady(8, 7)],
        );
        assert_eq!(
            estimates(&finding),
            [(NORMAL, expected(250.0, 500.0, 0.875), Verdict::Met)]
        );
    }

    /// 頻度が 0 の障害は、数えない。その障害の場面が回復しなくても、見積もりには入らない。
    #[test]
    fn デシジョンテーブル_頻度が0の障害の場面が回復しない_場面がない_なら_もう片方の障害だけで見積もる()
     {
        let unrecovered = normal((2.0, 0.0), recovered(40.0, 100), Recovery::DoesNotRecover);
        assert_eq!(
            estimates(&unrecovered),
            [(NORMAL, expected(200.0, 500.0, 0.9), Verdict::Met)]
        );
        // 場面の判定は満たさないなので、所見は満たさない。
        assert_eq!(unrecovered.verdict, Verdict::NotMet);
        let missing = finding(
            (2.0, 0.0),
            vec![failing(Load::Normal, CRASH, 60.0)],
            &[incident(8, 0, recovered(40.0, 100))],
        );
        assert_eq!(
            estimates(&missing),
            [(NORMAL, expected(200.0, 500.0, 0.9), Verdict::Met)]
        );
    }

    #[test]
    fn デシジョンテーブル_頻度のある障害の場面が_回復しない_打ち切り_障害に届かない_到着0件_場面なし_なら_上限なしで_not_met_か分からずに_undetermined()
     {
        let unknown = (Estimate::Unknown, Verdict::Undetermined);
        for (store, expected) in [
            (
                incident(8, 0, Recovery::DoesNotRecover),
                (Estimate::Unbounded, Verdict::NotMet),
            ),
            (incident(8, 0, Recovery::CutShort), unknown),
            (incident(8, 0, Recovery::FaultNotReached), unknown),
            (incident(0, 0, recovered(40.0, 5)), unknown),
        ] {
            let finding = finding(
                (0.0, 1.0),
                vec![scene(Load::Normal), failing(Load::Normal, STORE, 60.0)],
                &[steady(8, 8), store.clone()],
            );
            let (estimate, verdict) = expected;
            assert_eq!(
                estimates(&finding),
                [(NORMAL, estimate, verdict)],
                "{store:?}"
            );
        }
        // Store の障害だけを起こす場面がない。
        let missing = finding(
            (1.0, 1.0),
            vec![scene(Load::Normal), failing(Load::Normal, CRASH, 60.0)],
            &[steady(8, 8), incident(8, 0, recovered(40.0, 100))],
        );
        assert_eq!(
            estimates(&missing),
            [(NORMAL, Estimate::Unknown, Verdict::Undetermined)]
        );
        assert_eq!(missing.verdict, Verdict::Undetermined);
    }

    /// 回復しない障害と、測りきれない障害が両方あれば、回復しないほうを答える。
    #[test]
    fn 同値分割_停止は打ち切りで_store_の障害は回復しない_なら_上限なしで_not_met() {
        for (crash, store) in [
            (Recovery::CutShort, Recovery::DoesNotRecover),
            (Recovery::DoesNotRecover, Recovery::CutShort),
        ] {
            let finding = normal((1.0, 1.0), crash, store);
            assert_eq!(
                estimates(&finding),
                [(NORMAL, Estimate::Unbounded, Verdict::NotMet)]
            );
        }
    }

    /// 2 つの障害を重ねた場面は、1 回の損失を読むのに使わない。重なる頻度は、入力にない。
    #[test]
    fn 同値分割_停止と_store_の障害を重ねた場面だけ_なら_どちらの損失も分からない() {
        let both = raw::Scenario {
            load: Load::Normal,
            faults: [CRASH, STORE]
                .into_iter()
                .map(|fault| raw::TimedFault {
                    fault,
                    at: raw::FaultTime::At(60.0),
                })
                .collect(),
        };
        let mut spec = exact();
        spec.faults.store_failures = 1.0;
        spec.faults_per_year = Some(raw::FaultsPerYear {
            processor_crashes: ONCE_A_WINDOW,
            store_failures: ONCE_A_WINDOW,
        });
        let finding = slo_finding(findings_in(
            spec,
            SLO,
            vec![both],
            &[incident(8, 0, recovered(40.0, 100))],
        ));
        assert_eq!(
            estimates(&finding),
            [(NORMAL, Estimate::Unknown, Verdict::Undetermined)]
        );
    }

    /// 同じ障害の場面がいくつかあれば、損失のいちばん多いものを使う。
    #[test]
    fn 同値分割_停止の場面が2つで損失が100件と150件_なら_150件で数える() {
        for (first, second) in [(100, 150), (150, 100)] {
            let finding = finding(
                (2.0, 0.0),
                vec![
                    failing(Load::Normal, CRASH, 30.0),
                    failing(Load::Normal, CRASH, 60.0),
                ],
                &[
                    incident(8, 0, recovered(40.0, first)),
                    incident(8, 0, recovered(40.0, second)),
                ],
            );
            assert_eq!(
                estimates(&finding),
                [(NORMAL, expected(300.0, 500.0, 0.85), Verdict::Met)]
            );
        }
    }

    /// 負荷ごとに見積もる。ピークは 4,000 件が到着し、予算は 1,000 件。場面のない負荷は、見積もらない。
    #[test]
    fn デシジョンテーブル_通常とピークの場面_ピークの場面だけ_なら_通常ピークの順の2つと_ピークの1つ()
     {
        let both = finding(
            (2.0, 0.0),
            vec![
                failing(Load::Peak, CRASH, 60.0),
                failing(Load::Normal, CRASH, 60.0),
            ],
            &[
                incident(8, 0, recovered(40.0, 600)),
                incident(8, 0, recovered(40.0, 100)),
            ],
        );
        assert_eq!(
            estimates(&both),
            [
                (NORMAL, expected(200.0, 500.0, 0.9), Verdict::Met),
                (PEAK, expected(1_200.0, 1_000.0, 0.7), Verdict::NotMet),
            ]
        );
        assert_eq!(both.verdict, Verdict::NotMet);
        let peak = finding(
            (2.0, 0.0),
            vec![failing(Load::Peak, CRASH, 60.0)],
            &[incident(8, 0, recovered(40.0, 100))],
        );
        assert_eq!(
            estimates(&peak),
            [(PEAK, expected(200.0, 1_000.0, 0.95), Verdict::Met)]
        );
    }

    /// 失敗の見込みが到着を超えても、割合は 0 を下回らない。
    #[test]
    fn 境界値_見込みの失敗が到着の2000件を超える_なら_割合は0() {
        let finding = normal((30.0, 0.0), recovered(40.0, 100), recovered(40.0, 0));
        assert_eq!(
            estimates(&finding),
            [(NORMAL, expected(3_000.0, 500.0, 0.0), Verdict::NotMet)]
        );
    }

    /// 見込みの失敗は、障害と障害のあいだに構成が元に戻るものとして足す。
    #[test]
    fn デシジョンテーブル_頻度が0より大きい障害がある_どちらも0_なら_あるときだけ構成が戻る仮定を載せる()
     {
        let restored = Assumption {
            kind: AssumptionKind::RestoredBetweenIncidents,
            tested: Tested::NotTested,
        };
        // どの場面も Item を失わないので、回数で答えた場面はない。
        let unlimited = || recovered(40.0, 0);
        assert_eq!(normal((0.0, 0.0), unlimited(), unlimited()).assumptions, []);
        assert_eq!(
            normal((0.0, 0.5), unlimited(), unlimited()).assumptions,
            [restored]
        );
        assert_eq!(
            normal((0.5, 0.0), unlimited(), unlimited()).assumptions,
            [restored]
        );
    }
}

mod ピークが占める時間の割合が書いてあれば_通常とピークを混ぜて_1_つの見積もりにする {
    use slo_assess::{Basis, Estimate, Finding, Verdict};
    use slo_model::Load;
    use slo_model::unvalidated as raw;
    use slo_sim::{Recovery, Simulated};

    use crate::setup::{
        CRASH, NORMAL, PEAK, estimates, exact, failing, findings_in, incident, recovered, scene,
        slo_finding, steady,
    };

    /// 予算は 25%。期間は 1,000 秒。通常は 2,000 件、ピークは 4,000 件が到着する。
    const SLO: raw::Slo = raw::Slo::Availability {
        objective: 0.75,
        window: 1_000.0,
    };

    /// 1 年に 63,072 回起きる障害は、1,000 秒に 2 回起きる。
    const TWICE_A_WINDOW: f64 = 63_072.0;

    fn finding(
        peak_share: Option<f64>,
        scenarios: Vec<raw::Scenario>,
        runs: &[Simulated],
    ) -> Finding {
        let mut spec = exact();
        spec.peak_share = peak_share;
        spec.faults_per_year = Some(raw::FaultsPerYear {
            processor_crashes: TWICE_A_WINDOW,
            store_failures: 0.0,
        });
        slo_finding(findings_in(spec, SLO, scenarios, runs))
    }

    /// 通常とピークに、障害なしと、60 秒の停止の場面を 1 つずつ。停止は、通常で `normal` 件、ピークで `peak` 件を失う。
    fn four(peak_share: Option<f64>, normal: Recovery, peak: Recovery) -> Finding {
        finding(
            peak_share,
            vec![
                scene(Load::Normal),
                failing(Load::Normal, CRASH, 60.0),
                scene(Load::Peak),
                failing(Load::Peak, CRASH, 60.0),
            ],
            &[
                steady(8, 8),
                incident(8, 0, normal),
                steady(8, 8),
                incident(8, 0, peak),
            ],
        )
    }

    fn mixed(peak_share: f64) -> Basis {
        Basis::Mixed { peak_share }
    }

    fn expected(failures: f64, budget: f64, availability: f64) -> Estimate {
        Estimate::Expected {
            failures,
            budget,
            availability,
        }
    }

    /// 時間の 4 分の 1 がピーク。到着は 0.75 × 2,000 + 0.25 × 4,000 = 2,500 件で、予算は 625 件。
    /// 停止は期間に 2 回。通常のあいだに 1.5 回で 100 件ずつ、ピークのあいだに 0.5 回で 600 件ずつ。150 + 300 = 450 件。
    #[test]
    fn 同値分割_ピークが4分の1で停止が通常100件ピーク600件_なら_混ぜた1つの見積もりが450件で_met() {
        let finding = four(Some(0.25), recovered(40.0, 100), recovered(40.0, 600));
        assert_eq!(
            estimates(&finding),
            [(
                mixed(0.25),
                expected(450.0, 625.0, 1.0 - 450.0 / 2_500.0),
                Verdict::Met
            )]
        );
        assert_eq!(finding.verdict, Verdict::Met);
    }

    /// 同じ構成を、割合を書かずに見積もると、ピークがずっと続くほうは予算を超える。混ぜると、収まる。
    #[test]
    fn 同値分割_同じ構成で割合を書かない_なら_通常とピークの2つの見積もりでピークが_not_met() {
        let finding = four(None, recovered(40.0, 100), recovered(40.0, 600));
        assert_eq!(
            estimates(&finding),
            [
                (NORMAL, expected(200.0, 500.0, 0.9), Verdict::Met),
                (PEAK, expected(1_200.0, 1_000.0, 0.7), Verdict::NotMet),
            ]
        );
        assert_eq!(finding.verdict, Verdict::NotMet);
    }

    /// ピークの停止が 950 件なら、150 + 475 = 625 件で、予算ちょうど。951 件なら 625.5 件で、超える。
    #[test]
    fn 境界値_混ぜた見込みが予算ちょうどの625件と625_5件_なら_met_と_not_met() {
        for (peak, failures, verdict) in [(950, 625.0, Verdict::Met), (951, 625.5, Verdict::NotMet)]
        {
            let finding = four(Some(0.25), recovered(40.0, 100), recovered(40.0, peak));
            assert_eq!(
                estimates(&finding),
                [(
                    mixed(0.25),
                    expected(failures, 625.0, 1.0 - failures / 2_500.0),
                    verdict
                )],
                "{peak}"
            );
            assert_eq!(finding.verdict, verdict, "{peak}");
        }
    }

    /// 障害がなくても失敗する分も、時間の重みで混ぜる。通常は 8 件のうち 1 件、ピークは 8 件のうち 2 件。
    /// 0.75 × 2,000 × 1/8 + 0.25 × 4,000 × 2/8 = 187.5 + 250 = 437.5 件。停止は Item を失わない。
    #[test]
    fn 同値分割_障害なしの失敗が通常8分の1ピーク8分の2_なら_到着の重みで混ぜた437_5件() {
        let finding = finding(
            Some(0.25),
            vec![scene(Load::Normal), scene(Load::Peak)],
            &[steady(8, 7), steady(8, 6)],
        );
        // 停止の頻度があるのに、停止の場面がない。損失は分からない。
        assert_eq!(
            estimates(&finding),
            [(mixed(0.25), Estimate::Unknown, Verdict::Undetermined)]
        );
        let with_crashes = self::finding(
            Some(0.25),
            vec![
                scene(Load::Normal),
                failing(Load::Normal, CRASH, 60.0),
                scene(Load::Peak),
                failing(Load::Peak, CRASH, 60.0),
            ],
            &[
                steady(8, 7),
                incident(8, 1, recovered(40.0, 0)),
                steady(8, 6),
                incident(8, 2, recovered(40.0, 0)),
            ],
        );
        assert_eq!(
            estimates(&with_crashes),
            [(mixed(0.25), expected(437.5, 625.0, 0.825), Verdict::Met)]
        );
    }

    /// 割合が 0 なら、通常だけで数える。ピークの場面は要らず、回復しなくても入らない。1 なら、その逆である。
    #[test]
    fn 境界値_割合が0と1_なら_片方の負荷だけで数えもう片方の場面は要らない() {
        let normal_only = finding(
            Some(0.0),
            vec![scene(Load::Normal), failing(Load::Normal, CRASH, 60.0)],
            &[steady(8, 8), incident(8, 0, recovered(40.0, 100))],
        );
        assert_eq!(
            estimates(&normal_only),
            [(mixed(0.0), expected(200.0, 500.0, 0.9), Verdict::Met)]
        );
        let ignoring_peak = four(Some(0.0), recovered(40.0, 100), Recovery::DoesNotRecover);
        assert_eq!(
            estimates(&ignoring_peak),
            [(mixed(0.0), expected(200.0, 500.0, 0.9), Verdict::Met)]
        );
        let peak_only = finding(
            Some(1.0),
            vec![scene(Load::Peak), failing(Load::Peak, CRASH, 60.0)],
            &[steady(8, 8), incident(8, 0, recovered(40.0, 600))],
        );
        assert_eq!(
            estimates(&peak_only),
            [(mixed(1.0), expected(1_200.0, 1_000.0, 0.7), Verdict::NotMet)]
        );
    }

    /// 重みのある負荷に場面がなければ、見積もれない。重みのある負荷の障害が回復しなければ、上限がない。
    #[test]
    fn デシジョンテーブル_ピークの場面がない_ピークの停止が回復しない_なら_unknown_と_unbounded() {
        let missing = finding(
            Some(0.25),
            vec![scene(Load::Normal), failing(Load::Normal, CRASH, 60.0)],
            &[steady(8, 8), incident(8, 0, recovered(40.0, 100))],
        );
        assert_eq!(
            estimates(&missing),
            [(mixed(0.25), Estimate::Unknown, Verdict::Undetermined)]
        );
        let unrecovered = four(Some(0.25), recovered(40.0, 100), Recovery::DoesNotRecover);
        assert_eq!(
            estimates(&unrecovered),
            [(mixed(0.25), Estimate::Unbounded, Verdict::NotMet)]
        );
        // 測りきれない障害と、回復しない障害が両方あれば、回復しないほうを答える。
        let both = four(Some(0.25), Recovery::CutShort, Recovery::DoesNotRecover);
        assert_eq!(
            estimates(&both),
            [(mixed(0.25), Estimate::Unbounded, Verdict::NotMet)]
        );
    }

    /// 頻度を書かなければ、割合を書いても、見積もらない。
    #[test]
    fn 同値分割_割合だけを書いて頻度を書かない_なら_見積もりは出ない() {
        let mut spec = exact();
        spec.peak_share = Some(0.25);
        let finding = slo_finding(findings_in(
            spec,
            SLO,
            vec![scene(Load::Normal), scene(Load::Peak)],
            &[steady(8, 8), steady(8, 8)],
        ));
        assert_eq!(estimates(&finding), []);
    }
}

mod 閾値以内に成功した割合が障害のないどの場面でも目標以上なら_latency_を満たす {
    use slo_assess::{Finding, Observed, Verdict, findings};
    use slo_model::Load;
    use slo_model::unvalidated as raw;
    use slo_sim::{Completion, Simulated};

    use crate::setup::{
        CRASH, all_hold, backlog, counts, exact, failing, findings_for, findings_in, finished,
        observed, open, scene, scene_verdicts, slo_finding, validated, within,
    };

    /// 閾値は、1 件の処理時間と同じ 0.5 秒。処理時間より短い閾値は、どの Item も満たせない (ADR-0061)。
    const SLO: raw::Slo = raw::Slo::Latency {
        threshold: 0.5,
        objective: 0.75,
    };

    fn run(arrivals: u32, in_time: &[u32]) -> Simulated {
        open(within(counts(arrivals, arrivals), in_time), None)
    }

    fn judged(runs: Vec<Simulated>) -> (Vec<Observed>, Verdict) {
        let runs: Vec<_> = runs.into_iter().map(|run| (Load::Normal, run)).collect();
        let finding = slo_finding(findings_for(exact(), SLO, &runs));
        assert_eq!(finding.assumptions, []);
        // 計算した根拠はない。
        assert_eq!(finding.evidence.iter().count(), runs.len());
        (observed(&finding), finding.verdict)
    }

    fn in_time(succeeded: u32, arrivals: u32) -> Observed {
        Observed::Within {
            succeeded,
            arrivals,
        }
    }

    /// 母集団は到着した全 Item (`docs/design.md`)。目標は 75%。
    #[test]
    fn 境界値_8件のうち6件と5件が閾値以内_なら_met_と_not_met() {
        for (succeeded, verdict) in [(6, Verdict::Met), (5, Verdict::NotMet)] {
            assert_eq!(
                judged(vec![run(8, &[succeeded])]),
                (vec![in_time(succeeded, 8)], verdict)
            );
        }
    }

    #[test]
    fn 同値分割_満たす場面と満たさない場面_なら_場面ごとの判定を並べどちらが先でも_not_met() {
        let (met, not_met) = (Verdict::Met, Verdict::NotMet);
        for (runs, scenes) in [
            ([run(8, &[8]), run(8, &[1])], [met, not_met]),
            ([run(8, &[1]), run(8, &[8])], [not_met, met]),
        ] {
            let runs: Vec<_> = runs.into_iter().map(|run| (Load::Normal, run)).collect();
            let finding = slo_finding(findings_for(exact(), SLO, &runs));
            assert_eq!(scene_verdicts(&finding), scenes.map(Some));
            assert_eq!(finding.verdict, not_met);
        }
    }

    /// 障害の場面の割合は、観測の長さで変わる。見せるだけで、判定には使わない (ADR-0030)。
    #[test]
    fn デシジョンテーブル_障害のない場面と障害のある場面_なら_障害のない場面だけで判定し障害の場面の割合も根拠に残す()
     {
        let calm = || scene(Load::Normal);
        let faulty = || failing(Load::Normal, CRASH, 60.0);
        let (met, not_met) = (Verdict::Met, Verdict::NotMet);
        for (scenarios, in_time, scenes, verdict) in [
            (vec![calm(), faulty()], [8, 1], vec![Some(met), None], met),
            (vec![faulty(), calm()], [1, 8], vec![None, Some(met)], met),
            (
                vec![calm(), faulty()],
                [1, 8],
                vec![Some(not_met), None],
                not_met,
            ),
            (
                vec![faulty(), faulty()],
                [8, 8],
                vec![None, None],
                Verdict::Undetermined,
            ),
        ] {
            let runs = in_time.map(|in_time| run(8, &[in_time]));
            let finding = slo_finding(findings_in(exact(), SLO, scenarios, &runs));
            assert_eq!(scene_verdicts(&finding), scenes);
            assert_eq!(
                observed(&finding),
                in_time.map(|succeeded| self::in_time(succeeded, 8))
            );
            assert_eq!(finding.verdict, verdict);
        }
    }

    /// 測れなかった場面は、障害があっても判定に入れる。測れたことにしない。
    #[test]
    fn 同値分割_到着が0件の障害の場面_なら_測れなかったと答えて_undetermined() {
        let scenarios = vec![scene(Load::Normal), failing(Load::Normal, CRASH, 60.0)];
        let runs = [run(8, &[8]), run(0, &[0])];
        let finding = slo_finding(findings_in(exact(), SLO, scenarios, &runs));
        assert_eq!(
            scene_verdicts(&finding),
            [Some(Verdict::Met), Some(Verdict::Undetermined)]
        );
        assert_eq!(finding.verdict, Verdict::Undetermined);
    }

    #[test]
    fn 境界値_到着が0件と閾値以内の件数がない結果_なら_測れなかったと答えて_undetermined() {
        for unmeasured in [run(0, &[0]), run(8, &[])] {
            assert_eq!(
                judged(vec![run(8, &[8]), unmeasured]),
                (
                    vec![in_time(8, 8), Observed::NotMeasured],
                    Verdict::Undetermined
                )
            );
        }
    }

    /// `Counts::within` は、`Slo::Latency` ごとに 1 つ、書いた順に並ぶ。
    #[test]
    fn 同値分割_latency_が3つで閾値以内が8件と7件と1件_なら_書いた順に自分の件数を読む() {
        let mut spec = exact();
        spec.slos = vec![SLO, SLO, SLO];
        spec.scenarios = vec![scene(Load::Normal)];
        let spec = validated(&spec);
        let findings = findings(&spec, &all_hold(&spec), &[run(8, &[8, 7, 1])]);
        let slos: Vec<_> = findings[4..]
            .iter()
            .map(|finding| (observed(finding), finding.verdict))
            .collect();
        assert_eq!(
            slos,
            [
                (vec![in_time(8, 8)], Verdict::Met),
                (vec![in_time(7, 8)], Verdict::Met),
                (vec![in_time(1, 8)], Verdict::NotMet),
            ]
        );
    }

    #[test]
    fn 同値分割_全量が始めにある実行の結果_なら_その件数を読む() {
        let mut spec = backlog(8);
        spec.slos = vec![SLO];
        spec.scenarios = vec![scene(Load::Backlog)];
        let spec = validated(&spec);
        let run = finished(within(counts(8, 8), &[7]), Completion::Never);
        let finding = slo_finding(findings(&spec, &all_hold(&spec), &[run]));
        assert_eq!(
            (observed(&finding), finding.verdict),
            (vec![in_time(7, 8)], Verdict::Met)
        );
    }

    /// 場面と結果の数が合わないのは、検証を通った `Spec` と simulator の組では起きない。根拠のない所見は作らない。
    #[test]
    fn 境界値_結果が0件_なら_所見を作らない() {
        let mut spec = exact();
        spec.slos = vec![SLO];
        spec.scenarios = vec![scene(Load::Normal)];
        let spec = validated(&spec);
        let findings: Vec<Finding> = findings(&spec, &all_hold(&spec), &[]);
        assert_eq!(findings.len(), 4);
    }
}

mod どの場面でも全_item_が期限までに成功して終わるなら_completion_を満たす {
    use slo_assess::{Finding, Observed, Verdict, findings};
    use slo_model::Load;
    use slo_model::unvalidated as raw;
    use slo_sim::{Completion, Simulated};

    use crate::setup::{
        all_hold, backlog, counts, finish, finished, observed, scene, scene_verdicts, seconds,
        slo_finding, steady, validated,
    };

    const DEADLINE: f64 = 2_000.0;

    fn findings_of(runs: &[Simulated]) -> Vec<Finding> {
        let mut spec = backlog(2);
        spec.slos = vec![raw::Slo::Completion {
            deadline: DEADLINE,
            on_time: None,
        }];
        spec.scenarios = runs.iter().map(|_| scene(Load::Backlog)).collect();
        spec.scenarios.push(scene(Load::Backlog));
        let spec = validated(&spec);
        findings(&spec, &all_hold(&spec), runs)
    }

    fn judged(completions: &[Completion]) -> (Vec<Observed>, Verdict) {
        let runs: Vec<_> = completions
            .iter()
            .map(|&completion| finished(counts(2, 2), completion))
            .collect();
        let finding = slo_finding(findings_of(&runs));
        assert_eq!(finding.assumptions, []);
        assert_eq!(finding.evidence.iter().count(), runs.len());
        (observed(&finding), finding.verdict)
    }

    fn at(time: f64) -> Completion {
        Completion::At(seconds(time))
    }

    #[test]
    fn 境界値_期限ちょうどとその少しあとに終わる_なら_met_と_not_met() {
        for (time, verdict) in [
            (DEADLINE, Verdict::Met),
            (DEADLINE + 0.001, Verdict::NotMet),
        ] {
            assert_eq!(judged(&[at(time)]), (vec![finish(at(time))], verdict));
        }
    }

    /// あきらめた Item が 1 つでもあれば満たさない (`docs/design.md`)。
    #[test]
    fn デシジョンテーブル_成功しない_item_が残ると365日を過ぎて終わる_なら_どちらも_not_met() {
        for completion in [Completion::Never, Completion::AfterMaxSeconds] {
            assert_eq!(
                judged(&[completion]),
                (vec![finish(completion)], Verdict::NotMet)
            );
        }
    }

    #[test]
    fn 同値分割_期限以内の場面と成功しない_item_が残る場面_なら_場面ごとの判定を並べどちらが先でも_not_met()
     {
        let (early, never) = (at(1_100.0), Completion::Never);
        let (met, not_met) = (Verdict::Met, Verdict::NotMet);
        assert_eq!(judged(&[early, early]).1, met);
        for (completions, scenes) in [
            ([early, never], [met, not_met]),
            ([never, early], [not_met, met]),
        ] {
            let runs = completions.map(|completion| finished(counts(2, 2), completion));
            let finding = slo_finding(findings_of(&runs));
            assert_eq!(scene_verdicts(&finding), scenes.map(Some));
            assert_eq!(finding.verdict, not_met);
        }
    }

    /// 検証を通った `Spec` では起きない組。到着が続く実行に、終わる時刻はない。
    #[test]
    fn 同値分割_到着が続く実行の結果_なら_測れなかったと答えて_undetermined() {
        let finding = slo_finding(findings_of(&[steady(8, 8)]));
        assert_eq!(
            (observed(&finding), finding.verdict),
            (vec![Observed::NotMeasured], Verdict::Undetermined)
        );
    }

    /// 場面と結果の数が合わないのは、検証を通った `Spec` と simulator の組では起きない。根拠のない所見は作らない。
    #[test]
    fn 境界値_結果が0件_なら_所見を作らない() {
        assert_eq!(findings_of(&[]).len(), 3);
    }
}

mod 目標の割合と障害の頻度が書いてあれば_期限に間に合う確率を見積もって_completion_を判定する {
    use slo_assess::{Estimate, Finding, Verdict, findings};
    use slo_model::Load;
    use slo_model::unvalidated as raw;
    use slo_sim::{Completion, Simulated};

    use crate::setup::{
        CRASH, RUN, STORE, all_hold, backlog, counts, estimates, failing, scene, scene_verdicts,
        seconds, slo_finding, validated,
    };

    /// 実行は 1,000 に始まる。障害がなければ 32,536 に終わり、長さは 31,536 秒。1 年の 1,000 分の 1 である。
    /// 年に 125 回の障害は、実行のあいだに 0.125 回起きる。期限は 64,072 で、始めから期限までは、実行の長さの 2 倍である。
    /// 期限までには、0.25 回起きる。
    const END: f64 = 32_536.0;
    const DEADLINE: f64 = 64_072.0;
    const LATE: f64 = 64_072.5;

    fn at(time: f64) -> Completion {
        Completion::At(seconds(time))
    }

    /// 完了が `worst` で、時刻ごとの完了が `swept` の実行。
    fn run(worst: Completion, swept: &[Completion]) -> Simulated {
        Simulated::Backlog {
            counts: counts(2, 2),
            completion: worst,
            worst_fault_times: Vec::new(),
            swept: swept.to_vec(),
        }
    }

    fn sweep(fault: slo_model::Fault, points: f64) -> raw::Scenario {
        raw::Scenario {
            load: Load::Backlog,
            faults: vec![raw::TimedFault {
                fault,
                at: raw::FaultTime::Sweep { points },
            }],
        }
    }

    fn finding(
        on_time: Option<f64>,
        rates: Option<(f64, f64)>,
        scenarios: Vec<raw::Scenario>,
        runs: &[Simulated],
    ) -> Finding {
        let mut spec = backlog(2);
        spec.faults.store_failures = 1.0;
        spec.slos = vec![raw::Slo::Completion {
            deadline: DEADLINE,
            on_time,
        }];
        spec.faults_per_year =
            rates.map(|(processor_crashes, store_failures)| raw::FaultsPerYear {
                processor_crashes,
                store_failures,
            });
        spec.scenarios = scenarios;
        let spec = validated(&spec);
        slo_finding(findings(&spec, &all_hold(&spec), runs))
    }

    /// 障害なし、停止を 5 つの時刻で、Store の障害を 5 つの時刻で試す。5 つの時刻は、実行を 4 つの区間に分ける。
    /// 停止は、終わりの 2 つの時刻が間に合わない。その 2 つに接する 2 つの区間、つまり 4 分の 2 が、遅れる時刻である。
    /// Store の障害は、終わりの 1 つだけが間に合わない。4 分の 1 である。
    fn three(on_time: Option<f64>, rates: Option<(f64, f64)>) -> Finding {
        finding(
            on_time,
            rates,
            vec![scene(Load::Backlog), sweep(CRASH, 5.0), sweep(STORE, 5.0)],
            &[
                run(at(END), &[]),
                run(
                    at(LATE),
                    &[at(END), at(END), at(DEADLINE), at(LATE), at(LATE)],
                ),
                run(
                    at(LATE),
                    &[at(END), at(END), at(END), at(END), Completion::Never],
                ),
            ],
        )
    }

    /// 見積もりの数を、小数点以下 9 桁まで比べる。
    fn on_time(finding: &Finding) -> Vec<(i64, i64, i64, Verdict)> {
        let round = |number: f64| format!("{:.0}", number * 1e9).parse::<i64>().expect("整数");
        estimates(finding)
            .into_iter()
            .map(|(load, estimate, verdict)| {
                assert_eq!(load, RUN);
                let Estimate::OnTime {
                    on_time,
                    objective,
                    faults,
                } = estimate
                else {
                    panic!("間に合う確率の見積もりが出る: {estimate:?}");
                };
                (round(on_time), round(objective), round(faults), verdict)
            })
            .collect()
    }

    const MET: Option<Verdict> = Some(Verdict::Met);
    const NOT_MET: Option<Verdict> = Some(Verdict::NotMet);

    /// 目標か頻度のどちらかがなければ、見積もらない。どの場面でも間に合うことを求める。
    #[test]
    fn デシジョンテーブル_目標だけ_頻度だけ_どちらもない_なら_見積もりはなく障害の場面で_not_met() {
        for (objective, rates) in [
            (Some(0.5), None),
            (None, Some((125.0, 250.0))),
            (None, None),
        ] {
            let finding = three(objective, rates);
            assert_eq!(estimates(&finding), [], "{objective:?} {rates:?}");
            assert_eq!(scene_verdicts(&finding), [MET, NOT_MET, NOT_MET]);
            assert_eq!(finding.verdict, Verdict::NotMet);
        }
    }

    /// 停止は実行のあいだに 0.125 回、Store の障害は 0.25 回。遅れる時刻に起きる見込みは、0.125 × 2/4 + 0.25 × 1/4 = 0.125。
    /// 期限までには、合わせて 0.75 回起きる。2 回以上起きる分は、0.75 × 0.75 ÷ 2 = 0.28125 以下。
    /// 間に合う確率は、1 − 0.125 − 0.28125 = 0.59375 以上。
    #[test]
    fn 境界値_間に合う確率の見積もりが0_59375で目標が0_59375と0_594_なら_met_と_not_met() {
        for (objective, scaled, verdict) in [
            (0.59375, 593_750_000, Verdict::Met),
            (0.594, 594_000_000, Verdict::NotMet),
        ] {
            let finding = three(Some(objective), Some((125.0, 250.0)));
            assert_eq!(
                on_time(&finding),
                [(593_750_000, scaled, 750_000_000, verdict)]
            );
            assert_eq!(finding.verdict, verdict);
        }
    }

    /// 最悪の時刻に起きたら間に合わない場面は、完了を見せるだけにする。障害のない場面は、判定に使う。
    #[test]
    fn 同値分割_見積もる構成_なら_障害の場面は判定に使わず障害のない場面だけを判定する() {
        let finding = three(Some(0.5), Some((125.0, 250.0)));
        assert_eq!(scene_verdicts(&finding), [MET, None, None]);
        assert_eq!(finding.verdict, Verdict::Met);
        assert_eq!(finding.assumptions, []);
    }

    /// 頻度が 0 なら、障害は起きない。障害の場面は要らない。障害のない実行が間に合えば、確率は 1 である。
    #[test]
    fn 境界値_頻度がどちらも0で障害のない場面だけ_なら_確率1で障害の見込み0回() {
        let finding = finding(
            Some(1.0),
            Some((0.0, 0.0)),
            vec![scene(Load::Backlog)],
            &[run(at(END), &[])],
        );
        assert_eq!(
            on_time(&finding),
            [(1_000_000_000, 1_000_000_000, 0, Verdict::Met)]
        );
    }

    /// 障害のない実行が期限を過ぎるか、終わらなければ、間に合う実行はない。
    #[test]
    fn デシジョンテーブル_障害のない実行が期限を過ぎる_終わらない_なら_確率0で_not_met() {
        for (fault_free, faults) in [(at(LATE), 100_000_000), (Completion::Never, 0)] {
            let finding = finding(
                Some(0.5),
                Some((100.0, 0.0)),
                vec![scene(Load::Backlog), sweep(CRASH, 2.0)],
                &[
                    run(fault_free, &[]),
                    run(fault_free, &[fault_free, fault_free]),
                ],
            );
            assert_eq!(scene_verdicts(&finding), [NOT_MET, None]);
            // 終わらない実行には長さがないので、障害の見込みは数えない。期限を過ぎた実行は、期限までの 0.2 回を数える。
            let estimates = on_time(&finding);
            assert_eq!(estimates.len(), 1);
            let (probability, _, expected_faults, verdict) = estimates[0];
            assert_eq!((probability, verdict), (0, Verdict::NotMet));
            if faults == 0 {
                assert_eq!(expected_faults, 0);
            } else {
                assert!(expected_faults > faults, "{expected_faults}");
            }
            assert_eq!(finding.verdict, Verdict::NotMet);
        }
    }

    /// 頻度のある障害の、間に合わない割合が読めない。`Sweep` で試す場面がない、時刻を決めた場面しかない、
    /// 2 つの障害を重ねた場面しかない、時刻ごとの完了がない、障害のない場面がない。
    #[test]
    fn デシジョンテーブル_間に合わない割合か実行の長さが読めない5通り_なら_unknown_で_undetermined()
    {
        let both = raw::Scenario {
            load: Load::Backlog,
            faults: [CRASH, STORE]
                .into_iter()
                .map(|fault| raw::TimedFault {
                    fault,
                    at: raw::FaultTime::Sweep { points: 2.0 },
                })
                .collect(),
        };
        let early = || run(at(END), &[]);
        let swept = || run(at(END), &[at(END), at(END)]);
        for (label, scenarios, runs) in [
            ("場面なし", vec![scene(Load::Backlog)], vec![early()]),
            (
                "時刻を決めた場面",
                vec![scene(Load::Backlog), failing(Load::Backlog, CRASH, 1_500.0)],
                vec![early(), early()],
            ),
            (
                "重ねた場面",
                vec![scene(Load::Backlog), both],
                vec![early(), swept()],
            ),
            (
                "時刻ごとの完了なし",
                vec![scene(Load::Backlog), sweep(CRASH, 2.0)],
                vec![early(), early()],
            ),
            ("障害のない場面なし", vec![sweep(CRASH, 2.0)], vec![swept()]),
        ] {
            let finding = finding(Some(0.5), Some((100.0, 0.0)), scenarios, &runs);
            assert_eq!(
                estimates(&finding),
                [(RUN, Estimate::Unknown, Verdict::Undetermined)],
                "{label}"
            );
            assert_eq!(finding.verdict, Verdict::Undetermined, "{label}");
        }
    }

    /// 同じ障害を試す場面がいくつかあれば、遅れる時刻の割合の大きいほうを使う。
    #[test]
    fn 同値分割_停止を試す場面が2つで遅れる時刻の割合が4分の1と4分の3_なら_4分の3で数える() {
        let quarter = run(at(LATE), &[at(END), at(END), at(END), at(END), at(LATE)]);
        let three_quarters = run(at(LATE), &[at(END), at(END), at(LATE), at(LATE), at(LATE)]);
        for runs in [
            [run(at(END), &[]), quarter.clone(), three_quarters.clone()],
            [run(at(END), &[]), three_quarters, quarter],
        ] {
            let finding = finding(
                Some(0.5),
                Some((100.0, 0.0)),
                vec![scene(Load::Backlog), sweep(CRASH, 5.0), sweep(CRASH, 5.0)],
                &runs,
            );
            // 実行のあいだに 0.1 回、期限までに 0.2 回。1 − 0.1 × 3/4 − 0.2 × 0.2 ÷ 2 = 0.905
            assert_eq!(
                on_time(&finding),
                [(905_000_000, 500_000_000, 200_000_000, Verdict::Met)]
            );
        }
    }

    /// 試した時刻のうち、片方が遅れる区間は、まるごと遅れるものとして数える。遅れる時刻が、点のあいだに隠れていても、小さく見積もらない。
    /// 1 点だけなら、その点が遅れるかどうかで、全部か 0 かにする。割合を `r` とすると、確率は 1 − 0.1 r − 0.02。
    #[test]
    fn デシジョンテーブル_遅れる点の並び_なら_遅れる点に接する区間の割合で数える() {
        let (e, l) = (at(END), at(LATE));
        for (swept, expected) in [
            (vec![e, e, e], 980_000_000),
            (vec![l, e, e], 930_000_000),
            (vec![e, l, e], 880_000_000),
            (vec![e, e, l], 930_000_000),
            (vec![l, l, l], 880_000_000),
            (vec![e], 980_000_000),
            (vec![l], 880_000_000),
            (vec![e, e], 980_000_000),
            (vec![l, e], 880_000_000),
        ] {
            let finding = finding(
                Some(0.5),
                Some((100.0, 0.0)),
                vec![scene(Load::Backlog), sweep(CRASH, 3.0)],
                &[run(at(END), &[]), run(at(LATE), &swept)],
            );
            assert_eq!(
                on_time(&finding),
                [(expected, 500_000_000, 200_000_000, Verdict::Met)],
                "{swept:?}"
            );
        }
    }

    /// 障害が何回も起きる頻度では、2 回以上起きる分だけで 1 を超える。確率は 0 を下回らない。期限までに 4 回起きる。
    #[test]
    fn 境界値_停止が期限までに4回起きる頻度_なら_確率は0() {
        let finding = finding(
            Some(0.5),
            Some((2_000.0, 0.0)),
            vec![scene(Load::Backlog), sweep(CRASH, 2.0)],
            &[run(at(END), &[]), run(at(END), &[at(END), at(END)])],
        );
        assert_eq!(
            on_time(&finding),
            [(0, 500_000_000, 4_000_000_000, Verdict::NotMet)]
        );
    }

    /// 2 回以上起きる分は、実行の長さではなく、始めから期限までの長さで数える。障害が 1 回起きた実行は、長くなるからである。
    /// 期限を、始めから実行の長さの 4 倍にすると、期限までに 0.4 回起きる。1 − 0.4 × 0.4 ÷ 2 = 0.92。
    #[test]
    fn 同値分割_期限までが実行の長さの4倍_なら_2回以上起きる分を期限までの回数で数える() {
        let mut spec = backlog(2);
        spec.slos = vec![raw::Slo::Completion {
            deadline: 1_000.0 + 4.0 * 31_536.0,
            on_time: Some(0.5),
        }];
        spec.faults_per_year = Some(raw::FaultsPerYear {
            processor_crashes: 100.0,
            store_failures: 0.0,
        });
        spec.scenarios = vec![scene(Load::Backlog), sweep(CRASH, 2.0)];
        let spec = validated(&spec);
        let runs = [run(at(END), &[]), run(at(END), &[at(END), at(END)])];
        let finding = slo_finding(findings(&spec, &all_hold(&spec), &runs));
        assert_eq!(
            on_time(&finding),
            [(920_000_000, 500_000_000, 400_000_000, Verdict::Met)]
        );
    }

    /// 障害のない場面がいくつかあれば、いちばん遅い完了を、実行の長さにする。
    #[test]
    fn 同値分割_障害のない場面が2つで完了が32536と16768_なら_長いほうの実行のあいだの見込みで数える()
     {
        for completions in [[at(END), at(16_768.0)], [at(16_768.0), at(END)]] {
            let finding = finding(
                Some(0.5),
                Some((100.0, 0.0)),
                vec![
                    scene(Load::Backlog),
                    scene(Load::Backlog),
                    sweep(CRASH, 2.0),
                ],
                &[
                    run(completions[0], &[]),
                    run(completions[1], &[]),
                    run(at(LATE), &[at(LATE), at(LATE)]),
                ],
            );
            // どの時刻に起きても遅れる。長いほうの実行のあいだには 0.1 回起きる。期限までには 0.2 回。
            // 1 − 0.1 − 0.2 × 0.2 ÷ 2 = 0.88。短いほうで数えると、0.05 回で 0.93 になる。
            assert_eq!(
                on_time(&finding),
                [(880_000_000, 500_000_000, 200_000_000, Verdict::Met)]
            );
        }
    }
}
