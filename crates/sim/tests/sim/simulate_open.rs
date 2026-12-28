mod 待ち行列理論の閉じた式と一致する {
    use slo_model::Load;
    use slo_model::unvalidated::{Redelivery, ServiceTime};

    use crate::setup::{ROOMY, latency, run_open, seconds, web};

    /// M/M/3、到着 180 件/秒、処理 1 件 10 ミリ秒 (利用率 0.6)。
    ///
    /// 所要時間 T の分布は P(T > t) = (1 - C) e^(-μt) + C (δ e^(-μt) - μ e^(-δt)) / (δ - μ)。
    /// C は Erlang C で 0.35475、δ = 3μ - λ。p50 と p99 は、この式を Python で逆に解いた。
    ///
    /// 許容幅は、4 つの seed の平均の標準誤差の 5 倍。1 つの run の割合の標準偏差は、別に Python で書いた
    /// 待ち行列を 240 秒ずつ 300 回走らせて測った 0.00476 と 0.00112。待たない M/M/∞ なら 0.619 と 0.995 になり、落ちる。
    #[test]
    fn 同値分割_利用率6割の_m_m_3_なら_理論のp50とp99の手前に5割と99分が入る() {
        const P50: f64 = 0.009_639_466_807_006_63;
        const P99: f64 = 0.053_793_836_685_922_49;
        let mut spec = web();
        spec.workload = slo_model::unvalidated::Workload::Open {
            normal: 180.0,
            peak: 180.0,
        };
        spec.stage.pool.concurrency = 1.0;
        spec.stage.pool.service = ServiceTime::Exponential { mean: 0.01 };
        spec.stage.delivery.redelivery = Redelivery::ClientRetry { timeout: 100.0 };
        spec.slos = vec![latency(P50), latency(P99)];

        let mut shares = [0.0, 0.0];
        for seed in 1..=4 {
            let counts = run_open(&spec, Load::Normal, &[], seed, seconds(ROOMY)).counts;
            assert_eq!(counts.succeeded, counts.arrivals);
            for (share, within) in shares.iter_mut().zip(&counts.within) {
                *share += f64::from(within.succeeded) / f64::from(counts.arrivals) / 4.0;
            }
        }
        assert!((shares[0] - 0.5).abs() < 0.0119, "p50: {}", shares[0]);
        assert!((shares[1] - 0.99).abs() < 0.0028, "p99: {}", shares[1]);
    }
}

mod 負荷に応じた到着率で_240_秒は観測する {
    use slo_model::Load;

    use crate::setup::{run_open, seconds, seconds_at, web};

    /// 到着の件数はポアソン分布に従う。許容幅は標準偏差の 5 倍。
    #[test]
    fn 同値分割_通常200とピーク450_なら_240秒で48000件と108000件に近い() {
        for (load, mean) in [(Load::Normal, 48_000.0_f64), (Load::Peak, 108_000.0)] {
            let run = run_open(&web(), load, &[], 1, seconds_at(300, 450));
            assert_eq!((run.observed_seconds, run.incident), (240, None));
            let arrivals = f64::from(run.counts.arrivals);
            assert!((arrivals - mean).abs() < 5.0 * mean.sqrt(), "{arrivals}");
        }
    }

    #[test]
    fn 境界値_240秒とその1秒手前の上限_なら_上限で止まる() {
        for limit in [239, 240, 241] {
            let run = run_open(&web(), Load::Normal, &[], 1, seconds(limit));
            assert_eq!(run.observed_seconds, limit.min(240));
        }
    }
}

mod 構想メモと設計の_web_の数字を再現する {
    use slo_model::unvalidated::{StoreNodes, TimedFault, Workload};
    use slo_model::{Load, unvalidated as raw};
    use slo_sim::{Counts, Recovery, RunLimit};

    use crate::setup::{CRASH, ROOMY, STORE, at, run_open, seconds, seconds_at, web};

    fn share(part: u32, counts: &Counts) -> f64 {
        f64::from(part) / f64::from(counts.arrivals)
    }

    fn recovery(spec: &raw::Spec, fault: TimedFault, seed: u32, limit: RunLimit) -> Recovery {
        let run = run_open(spec, Load::Normal, &[fault], seed, limit);
        run.incident.expect("障害のある場面").recovery
    }

    /// 失った件数と、回復までの秒数。
    fn cost(recovery: Recovery) -> (u32, f64) {
        match recovery {
            Recovery::Recovered {
                after,
                extra_failures,
            } => (extra_failures, after.get()),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn 同値分割_200件毎秒でapp1台が停止_なら_成功率100パーセントで損失がなくlatencyも満たす() {
        for seed in 1..=3 {
            let run = run_open(
                &web(),
                Load::Normal,
                &[at(CRASH, 60.0)],
                seed,
                seconds(ROOMY),
            );
            assert_eq!(run.counts.succeeded, run.counts.arrivals);
            assert_eq!(run.counts.live_timeouts, 0);
            assert!(share(run.counts.within[0].succeeded, &run.counts) >= 0.99);
            assert_eq!(cost(run.incident.unwrap().recovery), (0, 0.0));
        }
    }

    /// プロトタイプの seed 1 から 10 は、損失が平均 49,514 で標準偏差 2,804、回復が平均 249 秒で標準偏差 14 秒。
    /// 乱数の列が違うので、平均から標準偏差の 5 倍までを通す。
    #[test]
    fn 同値分割_db_failover_30秒_なら_損失は約5万件で回復まで約250秒() {
        for seed in 1..=3 {
            let (lost, after) = cost(recovery(&web(), at(STORE, 60.0), seed, seconds(ROOMY)));
            assert!((35_494..=63_534).contains(&lost), "{lost}");
            assert!((179.0..=319.0).contains(&after), "{after}");
        }
    }

    /// 設計の表の数字 (`fixtures/sim/memo-web-failover-seed-1`)。回復までの秒数は、障害の時刻から、失敗が収まった秒の始まりまでを数える。
    #[test]
    fn 同値分割_db_failover_30秒を_seed_1_なら_48083件を失い242秒で回復し333秒で観測をやめる() {
        let run = run_open(&web(), Load::Normal, &[at(STORE, 60.0)], 1, seconds(ROOMY));
        assert_eq!(cost(run.incident.unwrap().recovery), (48_083, 242.0));
        assert_eq!(run.observed_seconds, 333);
    }

    /// プロトタイプの seed 1 から 10 は、損失が平均 10,379 で標準偏差 150、回復が 52 秒か 53 秒。
    #[test]
    fn 同値分割_retryなしのdb_failover_30秒_なら_損失は約1万件で回復まで約52秒() {
        let mut spec = web();
        spec.stage.delivery.max_attempts = 1.0;
        for seed in 1..=3 {
            let (lost, after) = cost(recovery(&spec, at(STORE, 60.0), seed, seconds(ROOMY)));
            assert!((9_629..=11_129).contains(&lost), "{lost}");
            assert!((50.0..=55.0).contains(&after), "{after}");
        }
    }

    /// retry が負荷を 3 倍の 600 件/秒にし、処理能力の 450 件/秒を超え続ける。上限は設計と同じ 600 秒。
    #[test]
    fn 同値分割_retry_3回のdb_failover_30秒_なら_600秒たっても回復しない() {
        let mut spec = web();
        spec.stage.delivery.max_attempts = 3.0;
        let recovery = recovery(&spec, at(STORE, 60.0), 1, seconds(600));
        assert_eq!(recovery, Recovery::DoesNotRecover);
    }

    /// プロトタイプの seed 1 から 10 は、成功率が 3.3% から 5.3%。
    #[test]
    fn 同値分割_処理能力を超える500件毎秒_なら_障害がなくても9割以上が失敗する() {
        let mut spec = web();
        spec.workload = Workload::Open {
            normal: 200.0,
            peak: 500.0,
        };
        let counts = run_open(&spec, Load::Peak, &[], 1, seconds_at(300, 500)).counts;
        assert!((0.90..0.99).contains(&share(counts.gave_up, &counts)));
    }

    /// 300 秒のうち 60 秒で失われる。そのあとは 1 件も成功しないので、成功するのは約 2 割である。
    /// 240 秒を見届けるので、「回復しない」と言える。
    #[test]
    fn 同値分割_1台のstoreが失われる300秒_なら_最後まで走り成功率は約2割で全部失われる() {
        let mut spec = web();
        spec.stage.store.nodes = StoreNodes::Single;
        spec.stage.delivery.max_attempts = 1.0;
        let run = run_open(&spec, Load::Normal, &[at(STORE, 60.0)], 1, seconds(300));
        assert!((0.18..=0.22).contains(&share(run.counts.succeeded, &run.counts)));
        assert_eq!(run.counts.lost, run.counts.succeeded);
        assert_eq!(run.incident.unwrap().recovery, Recovery::DoesNotRecover);
    }

    /// 20 秒の過負荷。プロトタイプの seed 1 から 10 は、成功率も 300 ms 以内も 0.9% から 1.7% で等しい。
    #[test]
    fn 同値分割_timeout_100ミリ秒の過負荷_なら_閾値以内の割合は全itemが分母で約1パーセント() {
        let mut spec = web();
        spec.stage.delivery.redelivery = raw::Redelivery::ClientRetry { timeout: 0.1 };
        spec.workload = Workload::Open {
            normal: 500.0,
            peak: 500.0,
        };
        let faults = [at(CRASH, 0.0)];
        let counts = run_open(&spec, Load::Normal, &faults, 1, seconds_at(20, 500)).counts;
        assert_eq!(counts.within[0].succeeded, counts.succeeded);
        assert!((0.003..0.03).contains(&share(counts.succeeded, &counts)));
    }
}

mod 最後の障害のあと失敗の差が_30_秒続けて_0_なら回復とする {
    use slo_model::Load;
    use slo_model::unvalidated::{
        Redelivery, Replication, ServiceTime, Spec, StoreNodes, TimedFault, Workload,
    };
    use slo_sim::{Recovery, RunLimit};

    use crate::setup::{CRASH, ROOMY, STORE, at, run_open, seconds, seconds_at, web};

    fn recovery(spec: &Spec, faults: &[TimedFault], seed: u32, limit: RunLimit) -> Recovery {
        let run = run_open(spec, Load::Normal, faults, seed, limit);
        run.incident.expect("障害のある場面").recovery
    }

    fn recovered_after(recovery: Recovery) -> Option<f64> {
        match recovery {
            Recovery::Recovered { after, .. } => Some(after.get()),
            Recovery::DoesNotRecover | Recovery::CutShort | Recovery::FaultNotReached => None,
        }
    }

    /// 停止は retry が救うので、障害のあとは始めから静かである。それでも、240 秒を見届けるまでは回復と言わない。
    /// 直後の静かな 30 秒を、回復と取り違えないためである (ADR-0026、ADR-0053)。
    #[test]
    fn 境界値_障害から239秒後と240秒後の上限_なら_240秒を見届けたときだけ回復() {
        let faults = [at(CRASH, 60.0)];
        for limit in [91, 299] {
            assert_eq!(
                recovery(&web(), &faults, 1, seconds(limit)),
                Recovery::CutShort,
                "{limit}"
            );
        }
        let recovered = recovery(&web(), &faults, 1, seconds(300));
        assert_eq!(recovered_after(recovered), Some(0.0));
    }

    /// 秒数の上限が 600 秒なら、360 秒より遅い障害は、240 秒を見届けられない。
    #[test]
    fn 境界値_上限600秒で障害が360秒と361秒と560秒_なら_360秒だけ回復で残りは打ち切り() {
        for (fault, expected) in [(360.0, Some(0.0)), (361.0, None), (560.0, None)] {
            let recovery = recovery(&web(), &[at(CRASH, fault)], 1, seconds(600));
            assert_eq!(recovered_after(recovery), expected, "{fault}");
            assert_eq!(
                recovery == Recovery::CutShort,
                expected.is_none(),
                "{fault}"
            );
        }
    }

    /// retry が 3 回なら、DB の障害のあと失敗が収まらない。それを「回復しない」と言うのは、240 秒を見届けたときだけである。
    /// 見ていない時間について、回復しないとは言わない (ADR-0038、ADR-0053)。
    #[test]
    fn 境界値_失敗が続く構成で障害から239秒後と240秒後の上限_なら_打ち切りと回復しない() {
        let mut spec = web();
        spec.stage.delivery.max_attempts = 3.0;
        let faults = [at(STORE, 60.0)];
        assert_eq!(
            recovery(&spec, &faults, 1, seconds(299)),
            Recovery::CutShort
        );
        assert_eq!(
            recovery(&spec, &faults, 1, seconds(300)),
            Recovery::DoesNotRecover
        );
    }

    #[test]
    fn 境界値_最後の障害の時刻とその1秒後の上限_なら_障害に届かないと打ち切り() {
        let faults = [at(CRASH, 60.0), at(CRASH, 10.0)];
        assert_eq!(
            recovery(&web(), &faults, 1, seconds(60)),
            Recovery::FaultNotReached
        );
        assert_eq!(
            recovery(&web(), &faults, 1, seconds(61)),
            Recovery::CutShort
        );
    }

    #[test]
    fn 同値分割_秒の途中の障害_なら_次の秒から数える() {
        let recovered = recovery(&web(), &[at(CRASH, 60.25)], 1, seconds(ROOMY));
        assert_eq!(recovered_after(recovered), Some(0.75));
    }

    #[test]
    fn 同値分割_最後の障害のあと_なら_240秒は観測する() {
        let run = run_open(&web(), Load::Normal, &[at(CRASH, 60.0)], 1, seconds(ROOMY));
        assert_eq!(run.observed_seconds, 300);
    }

    /// 停止後の処理能力は毎秒 10 件、負荷は 11 件。列が timeout の 5 秒ぶんに伸びるまで、平均 50 秒かかる。
    #[test]
    fn 同値分割_処理能力が負荷をわずかに下回る_なら_直後の静かな時間を回復と取り違えない() {
        let mut spec = web();
        spec.workload = Workload::Open {
            normal: 11.0,
            peak: 11.0,
        };
        spec.stage.pool.replicas = 2.0;
        spec.stage.pool.concurrency = 1.0;
        spec.stage.pool.service = ServiceTime::Exponential { mean: 0.1 };
        spec.stage.delivery.redelivery = Redelivery::ClientRetry { timeout: 5.0 };
        for seed in 1..=5 {
            let recovery = recovery(&spec, &[at(CRASH, 60.0)], seed, seconds_at(600, 11));
            assert_eq!(recovery, Recovery::DoesNotRecover, "{seed}");
        }
    }

    /// 上の構成で、秒数の上限は 600 秒のまま、到着の件数の上限を変える。毎秒 11 件なので、
    /// 3,300 件は約 300 秒、550 件は約 50 秒で届く。秒数の上限まで見ていなければ、回復しないとは言わない (ADR-0038)。
    #[test]
    fn デシジョンテーブル_到着の上限が600秒ぶんより多いと300秒ぶんと50秒ぶん_なら_回復しないと打ち切りと障害に届かない()
     {
        let mut spec = web();
        spec.workload = Workload::Open {
            normal: 11.0,
            peak: 11.0,
        };
        spec.stage.pool.replicas = 2.0;
        spec.stage.pool.concurrency = 1.0;
        spec.stage.pool.service = ServiceTime::Exponential { mean: 0.1 };
        spec.stage.delivery.redelivery = Redelivery::ClientRetry { timeout: 5.0 };
        for (arrivals, expected) in [
            (10_000, Recovery::DoesNotRecover),
            (3_300, Recovery::CutShort),
            (550, Recovery::FaultNotReached),
        ] {
            let limit = RunLimit::try_new(600, arrivals).expect("OPEN 以下");
            let run = run_open(&spec, Load::Normal, &[at(CRASH, 60.0)], 1, limit);
            assert_eq!(
                run.incident.expect("障害のある場面").recovery,
                expected,
                "{arrivals}"
            );
            let stopped_by_seconds = run.observed_seconds == 600;
            assert_eq!(
                stopped_by_seconds,
                expected == Recovery::DoesNotRecover,
                "{arrivals}"
            );
        }
    }

    /// 停止は retry が救うので、失敗は増えない。それでも、240 秒を見届ける前に到着の上限で止まったら、
    /// 回復したとは言わない。直後の静かな時間を回復と取り違えないためである (ADR-0038)。
    /// 200 件/秒なので、30,000 件は約 150 秒で届く。
    #[test]
    fn 境界値_到着の上限が150秒ぶんと450秒ぶん_なら_打ち切りと回復() {
        let faults = [at(CRASH, 60.0)];
        let cut = RunLimit::try_new(600, 30_000).expect("OPEN 以下");
        assert_eq!(recovery(&web(), &faults, 1, cut), Recovery::CutShort);
        let roomy = RunLimit::try_new(600, 90_000).expect("OPEN 以下");
        assert_eq!(
            recovered_after(recovery(&web(), &faults, 1, roomy)),
            Some(0.0)
        );
    }

    /// 処理が平均 1 秒、timeout が 2 秒なので、待たなくても e^-2 の 14% が失敗する。
    /// failover が 0 秒なら、障害は何も変えない。処理役が半分になると、毎秒 1 件の処理能力が負荷の 1.2 件を下回る。
    #[test]
    fn デシジョンテーブル_障害なしでも失敗する構成と障害の害の有無_なら_増えたときだけ回復しない() {
        let mut spec = web();
        spec.workload = Workload::Open {
            normal: 1.2,
            peak: 1.2,
        };
        spec.stage.delivery.max_attempts = 1.0;
        spec.stage.delivery.redelivery = Redelivery::ClientRetry { timeout: 2.0 };
        spec.stage.pool.replicas = 2.0;
        spec.stage.pool.concurrency = 1.0;
        spec.stage.pool.service = ServiceTime::Exponential { mean: 1.0 };
        spec.stage.store.nodes = StoreNodes::Standby {
            replication: Replication::Sync,
            failover: 0.0,
        };
        for seed in 1..=3 {
            let run = |fault| {
                run_open(
                    &spec,
                    Load::Normal,
                    &[at(fault, 60.0)],
                    seed,
                    seconds_at(600, 2),
                )
            };
            let harmless = run(STORE);
            let incident = harmless.incident.unwrap();
            assert!(incident.baseline_failures > 0);
            assert_eq!(harmless.counts.gave_up, incident.baseline_failures);
            let Recovery::Recovered {
                after,
                extra_failures,
            } = incident.recovery
            else {
                panic!("{incident:?}");
            };
            assert_eq!((after.get(), extra_failures), (0.0, 0));

            let harmful = run(CRASH).incident.unwrap();
            assert_eq!(harmful.recovery, Recovery::DoesNotRecover);
        }
    }

    /// failover のあいだの失敗は回復より前にある。回復したあとの失敗は、障害なしと同じだけになる。
    #[test]
    fn 同値分割_回復した実行_なら_失敗の合計は障害なしの失敗と損失の和() {
        let run = run_open(&web(), Load::Normal, &[at(STORE, 60.0)], 1, seconds(ROOMY));
        let incident = run.incident.unwrap();
        let Recovery::Recovered { extra_failures, .. } = incident.recovery else {
            panic!("{incident:?}");
        };
        assert!(extra_failures > 0);
        assert_eq!(
            run.counts.gave_up,
            incident.baseline_failures + extra_failures
        );
    }
}

mod 引き継ぎの最中に来た_store_の障害は_引き継ぎが終わった時点で起こす {
    use slo_model::Load;
    use slo_sim::Recovery;

    use crate::setup::{ROOMY, STORE, at, run_open, seconds, web};

    /// DB は同期複製で、引き継ぎに 30 秒かかる。60 秒の障害のあと、90 秒に引き継ぎが終わる。
    /// 2 回目の障害が 70 秒 (引き継ぎの最中) でも、100 秒 (引き継ぎのあと) でも、引き継いだ node が失われる。
    /// 成功した書き込みが失われ、失敗は収まらない。最中の障害を黙って捨てると、70 秒の場面だけが「回復した」になる (ADR-0056)。
    #[test]
    fn デシジョンテーブル_2回目の障害が引き継ぎの最中とあと_なら_どちらも書き込みが失われて回復しない()
     {
        let mut spec = web();
        spec.faults.store_failures = 2.0;
        for second in [70.0, 100.0] {
            let faults = [at(STORE, 60.0), at(STORE, second)];
            let run = run_open(&spec, Load::Normal, &faults, 1, seconds(ROOMY));
            assert!(run.counts.lost > 0, "{second}");
            assert_eq!(
                run.incident.expect("障害のある場面").recovery,
                Recovery::DoesNotRecover,
                "{second}"
            );
        }
    }

    /// 1 回だけなら、引き継ぎのあとに回復する。書き込みは失われない。
    #[test]
    fn 同値分割_障害が1回_なら_書き込みは失われず回復する() {
        let run = run_open(&web(), Load::Normal, &[at(STORE, 60.0)], 1, seconds(ROOMY));
        assert_eq!(run.counts.lost, 0);
        assert!(matches!(
            run.incident.expect("障害のある場面").recovery,
            Recovery::Recovered { .. }
        ));
    }
}

mod 上限に届いたら到着を止め打ち切ったことが分かる結果を返す {
    use slo_model::Load;
    use slo_sim::{Recovery, RunLimit};

    use crate::setup::{CRASH, ROOMY, at, run_open, seconds, web};

    /// 200 件/秒なので、1,000 件は約 5 秒で届く。秒数の上限より前に止まるので、回復しないとも言わない (ADR-0038)。
    #[test]
    fn 境界値_件数の上限が1000件_なら_ちょうど1000件で止まり回復したとも回復しないとも言わない() {
        let limit = RunLimit::try_new(ROOMY, 1_000).unwrap();
        for (time, expected) in [(1.0, Recovery::CutShort), (60.0, Recovery::FaultNotReached)] {
            let run = run_open(&web(), Load::Normal, &[at(CRASH, time)], 1, limit);
            assert_eq!((run.counts.arrivals, run.counts.pending), (1_000, 0));
            assert!((4..=6).contains(&run.observed_seconds));
            assert_eq!(run.incident.unwrap().recovery, expected);
        }
    }

    /// 上限の時刻に処理中だった Item は、成功にも失敗にも数えない。200 件/秒で 20 ミリ秒なら平均 4 件。
    #[test]
    fn 境界値_秒数の上限が100秒_なら_処理中のitemは未決のまま残る() {
        let run = run_open(&web(), Load::Normal, &[], 1, seconds(100));
        assert_eq!((run.observed_seconds, run.counts.gave_up), (100, 0));
        assert!((1..=20).contains(&run.counts.pending), "{:?}", run.counts);
    }

    #[test]
    fn 境界値_上限が0_なら_何も到着しない() {
        for limit in [seconds(0), RunLimit::try_new(ROOMY, 0).unwrap()] {
            let run = run_open(&web(), Load::Normal, &[], 1, limit);
            assert_eq!((run.observed_seconds, run.counts.arrivals), (0, 0));
        }
    }
}

mod 障害や対策が違っても同じ_item_が同じ時刻に到着する {
    use slo_model::Load;
    use slo_model::unvalidated::Workload;

    use crate::setup::{CRASH, at, run_open, seconds, seconds_at, web};

    /// 障害なしでも溢れる負荷。`baseline_failures` は、障害のない場面のあきらめに等しい。
    #[test]
    fn 同値分割_溢れる負荷の停止_なら_障害なしの失敗は障害のない場面と等しい() {
        let mut spec = web();
        spec.workload = Workload::Open {
            normal: 600.0,
            peak: 600.0,
        };
        let run = |faults| run_open(&spec, Load::Normal, faults, 1, seconds_at(30, 600));
        let fault_free = run(&[]).counts;
        let crashed = run(&[at(CRASH, 10.0)]);
        assert!(fault_free.gave_up > 0);
        assert_eq!(crashed.counts.arrivals, fault_free.arrivals);
        assert_eq!(
            crashed.incident.unwrap().baseline_failures,
            fault_free.gave_up
        );
    }

    #[test]
    fn 同値分割_retryの回数と処理役の台数を変える_なら_到着の件数は同じで_seedを変えると違う() {
        let arrivals = |max_attempts: f64, replicas: f64, seed| {
            let mut spec = web();
            spec.stage.delivery.max_attempts = max_attempts;
            spec.stage.pool.replicas = replicas;
            run_open(&spec, Load::Normal, &[], seed, seconds(30))
                .counts
                .arrivals
        };
        assert_eq!(arrivals(1.0, 3.0, 1), arrivals(5.0, 1.0, 1));
        assert_ne!(arrivals(1.0, 3.0, 1), arrivals(1.0, 3.0, 2));
    }
}
