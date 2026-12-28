//! 場面の構成が長く続くと満たせないことを、待ち行列の式で答える (ADR-0052)。
//!
//! 期待値は、M/M/c の定常の式を手で解いた値である。枠 `c` 個、1 つの枠が 1 秒に 1 件を終え、1 秒に `λ` 件が到着する。
//! - 枠 1 個、`λ` = 0.5。待つ確率は 0.5。`t` 秒より長く待つ確率は 0.5 e^(−0.5t)。`t` 秒までに終わらない確率は e^(−0.5t)。
//! - 枠 2 個、`λ` = 0.5。待つ確率は 0.1。`t` 秒までに終わらない確率は 1.2 e^(−t) − 0.2 e^(−1.5t)。
//! - 枠 2 個、`λ` = 1。待つ確率は 1/3。`t` 秒までに終わらない確率は (1 + t/3) e^(−t)。

use slo_assess::{Finding, Observed, Unsteady, Verdict};
use slo_model::Load;
use slo_model::unvalidated as raw;
use slo_sim::Simulated;

use crate::setup::{exact, findings_in, scene, slo_finding, steady};

/// 処理時間が平均 1 秒の指数分布で、枠が `slots` 個の構成。1 秒に `rate` 件が到着し、`attempts` 回まで送り、
/// client は `timeout` 秒で timeout する。
fn queue(slots: f64, rate: f64, attempts: f64, timeout: f64) -> raw::Spec {
    let mut spec = exact();
    spec.stage.pool = raw::Pool {
        replicas: slots,
        concurrency: 1.0,
        service: raw::ServiceTime::Exponential { mean: 1.0 },
    };
    spec.workload = raw::Workload::Open {
        normal: rate,
        peak: rate,
    };
    spec.stage.delivery.max_attempts = attempts;
    spec.stage.delivery.redelivery = raw::Redelivery::ClientRetry { timeout };
    spec
}

fn availability(objective: f64, window: f64) -> raw::Slo {
    raw::Slo::Availability { objective, window }
}

/// 観測は、8 件が到着して、どれも成功した。失敗は見えていない。
fn quiet() -> Simulated {
    steady(8, 8)
}

/// 障害のない場面が 1 つの所見。観測では失敗が見えていない。
fn judged(spec: raw::Spec, slo: raw::Slo) -> (Observed, Verdict) {
    let scenes = vec![scene(Load::Normal)];
    let finding = slo_finding(findings_in(spec, slo, scenes, &[quiet()]));
    (only(&finding), finding.verdict)
}

fn only(finding: &Finding) -> Observed {
    match &crate::setup::observed(finding)[..] {
        [observed] => observed.clone(),
        other => panic!("場面は 1 つ: {other:?}"),
    }
}

fn unsteady(observed: &Observed) -> Option<Unsteady> {
    match observed {
        Observed::Unsteady(reason) => Some(*reason),
        _ => None,
    }
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-12 * expected.abs(),
        "{actual} は {expected} と違う"
    );
}

/// e^(−1)、e^(−2)、e^(−3)。標準ライブラリの指数関数は、機械で最後の桁が違いうるので、使わない (ADR-0005)。
const E_1: f64 = 0.367_879_441_171_442_33;
const E_2: f64 = 0.135_335_283_236_612_7;
const E_3: f64 = 0.049_787_068_367_863_944;

const SEEN: Observed = Observed::Steady {
    failed: 0,
    arrivals: 8,
};

mod 負荷が処理能力以上の場面は_観測によらず満たさないと答える {
    use slo_assess::{Observed, Unsteady, Verdict};
    use slo_model::Load;
    use slo_model::unvalidated as raw;

    use super::{SEEN, availability, judged, only, quiet};
    use crate::setup::{CRASH, exact, failing, findings_in, incident, recovered, slo_finding};

    fn overloaded(rate: f64, capacity: f64) -> Observed {
        Observed::Unsteady(Unsteady::Overloaded { rate, capacity })
    }

    /// `exact` は、処理時間が固定の 0.5 秒で、12 個の枠が毎秒 24 件を処理する。処理時間の分布によらず答える。
    #[test]
    fn 境界値_負荷が毎秒23件半と24件_なら_観測どおりの_met_と_伸び続けるので_not_met() {
        for (rate, expected) in [
            (23.5, (SEEN, Verdict::Met)),
            (24.0, (overloaded(24.0, 24.0), Verdict::NotMet)),
        ] {
            let mut spec = exact();
            spec.workload = raw::Workload::Open {
                normal: rate,
                peak: rate,
            };
            assert_eq!(
                judged(spec, availability(0.75, 1_000.0)),
                expected,
                "{rate}"
            );
        }
    }

    /// 止まった処理役は戻らない。場面の停止 1 回のあとは、2 台が毎秒 16 件を処理する。
    /// 観測は「損失 0 件で回復した」でも、16 件が届き続ければ、待ち行列は伸び続ける。
    #[test]
    fn 境界値_停止のある場面で負荷が毎秒15件半と16件_なら_何回でもと_not_met() {
        for (rate, expected) in [
            (
                15.5,
                Observed::Incident(slo_assess::IncidentAllowance::Unlimited),
            ),
            (16.0, overloaded(16.0, 16.0)),
        ] {
            let mut spec = exact();
            spec.workload = raw::Workload::Open {
                normal: rate,
                peak: rate,
            };
            let scenes = vec![failing(Load::Normal, CRASH, 60.0)];
            let runs = [incident(8, 0, recovered(0.0, 0))];
            let slo = availability(0.75, 1_000.0);
            let finding = slo_finding(findings_in(spec, slo, scenes, &runs));
            assert_eq!(only(&finding), expected, "{rate}");
            assert_eq!(finding.verdict == Verdict::NotMet, rate >= 16.0, "{rate}");
        }
    }

    /// 場面に停止が 2 つあれば、2 台ぶんを引く。1 台が毎秒 8 件を処理する。
    #[test]
    fn 同値分割_停止が2つの場面で負荷が毎秒8件_なら_残りの1台の処理能力と比べる() {
        let mut spec = exact();
        spec.workload = raw::Workload::Open {
            normal: 8.0,
            peak: 8.0,
        };
        spec.faults.processor_crashes = 2.0;
        let mut scene = failing(Load::Normal, CRASH, 60.0);
        scene
            .faults
            .extend(failing(Load::Normal, CRASH, 90.0).faults);
        let runs = [incident(8, 0, recovered(0.0, 0))];
        let slo = availability(0.75, 1_000.0);
        let finding = slo_finding(findings_in(spec, slo, vec![scene], &runs));
        assert_eq!(only(&finding), overloaded(8.0, 8.0));
    }

    /// Latency も同じ。待ち行列が伸び続ければ、閾値以内の割合は下がり続ける。
    #[test]
    fn 境界値_latency_で負荷が毎秒23件半と24件_なら_観測どおりの_met_と_not_met() {
        let slo = raw::Slo::Latency {
            threshold: 0.25,
            objective: 0.75,
        };
        for (rate, not_met) in [(23.5, false), (24.0, true)] {
            let mut spec = exact();
            spec.workload = raw::Workload::Open {
                normal: rate,
                peak: rate,
            };
            let run =
                crate::setup::open(crate::setup::within(crate::setup::counts(8, 8), &[8]), None);
            let scenes = vec![crate::setup::scene(Load::Normal)];
            let finding = slo_finding(findings_in(spec, slo, scenes, &[run]));
            assert_eq!(finding.verdict == Verdict::NotMet, not_met, "{rate}");
            assert_eq!(only(&finding) == overloaded(24.0, 24.0), not_met, "{rate}");
        }
        // 使っていない補助を、ここで使う。
        let _ = quiet();
    }
}

mod 再送のない構成は_定常で_timeout_までに終わらない割合をエラーバジェットと比べる {
    use slo_assess::{Unsteady, Verdict};

    use slo_model::unvalidated as raw;

    use super::{E_1, E_2, E_3, SEEN, availability, close, judged, queue, unsteady};

    fn share(slots: f64, rate: f64, timeout: f64) -> f64 {
        let (observed, verdict) = judged(
            queue(slots, rate, 1.0, timeout),
            availability(0.999, 1_000.0),
        );
        // 失敗してよい割合は 0.1%。どの例の割合も、それより大きい。
        assert_eq!(verdict, Verdict::NotMet);
        match unsteady(&observed) {
            Some(Unsteady::TimesOut { share }) => share,
            other => panic!("timeout までに終わらない割合で答える: {other:?}"),
        }
    }

    #[test]
    fn デシジョンテーブル_枠が1個と2個で式の3つの形_なら_手で解いた値() {
        // 枠 1 個、毎秒 0.5 件、timeout 2 秒。e^(−1)。
        close(share(1.0, 0.5, 2.0), E_1);
        // 枠 2 個、毎秒 0.5 件、timeout 2 秒。1.2 e^(−2) − 0.2 e^(−3)。
        close(share(2.0, 0.5, 2.0), 1.2 * E_2 - 0.2 * E_3);
        // 枠 2 個、毎秒 1 件、timeout 3 秒。列が減る速さと、処理の速さが等しい。2 e^(−3)。
        close(share(2.0, 1.0, 3.0), 2.0 * E_3);
    }

    /// 時間の単位を半分にしても、同じ値になる。枠 1 個が 1 件を平均 0.5 秒で処理し、毎秒 1 件が届き、timeout は 1 秒。e^(−1)。
    /// 枠 2 個で毎秒 2 件、timeout 1.5 秒なら、列が減る速さと処理の速さが等しく、2 e^(−3)。
    #[test]
    fn デシジョンテーブル_処理時間の平均が0_5秒の2つの構成_なら_時間を半分にした値() {
        let half = |slots: f64, rate: f64, timeout: f64| {
            let mut spec = queue(slots, rate, 1.0, timeout);
            spec.stage.pool.service = raw::ServiceTime::Exponential { mean: 0.5 };
            let (observed, _) = judged(spec, availability(0.999, 1_000.0));
            match unsteady(&observed) {
                Some(Unsteady::TimesOut { share }) => share,
                other => panic!("timeout までに終わらない割合で答える: {other:?}"),
            }
        };
        close(half(1.0, 1.0, 1.0), E_1);
        close(half(2.0, 2.0, 1.5), 2.0 * E_3);
    }

    /// 失敗してよい割合が 100% なら、全部が timeout までに終わらなくても、満たす。
    /// timeout が極端に短いと、終わらない割合は、ちょうど 1 になる。
    #[test]
    fn 境界値_終わらない割合が失敗してよい割合とちょうど同じ_なら_観測どおりの_met() {
        let spec = queue(1.0, 0.5, 1.0, 1e-300);
        assert_eq!(
            judged(spec, availability(0.0, 1_000.0)),
            (SEEN, Verdict::Met)
        );
    }

    /// 枠 1 個、毎秒 0.5 件、timeout 2 秒。終わらない割合は e^(−1) で、約 36.79%。
    #[test]
    fn 境界値_失敗してよい割合が36パーセントと37パーセント_なら_not_met_と観測どおりの_met() {
        let spec = || queue(1.0, 0.5, 1.0, 2.0);
        let (observed, verdict) = judged(spec(), availability(0.64, 1_000.0));
        assert_eq!(verdict, Verdict::NotMet);
        assert!(matches!(
            unsteady(&observed),
            Some(Unsteady::TimesOut { .. })
        ));
        assert_eq!(
            judged(spec(), availability(0.63, 1_000.0)),
            (SEEN, Verdict::Met)
        );
    }
}

mod 再送が処理能力を超える構成は_期間に_timeout_まで待つ_item_が出る見込みなら満たさないと答える {
    use slo_assess::{Unsteady, Verdict};

    use super::{E_1, SEEN, availability, close, judged, queue, unsteady};

    /// 枠 1 個、毎秒 0.5 件、2 回まで送る。全部が再送されると毎秒 1 件で、処理能力と同じになる。
    /// 2 秒より長く待つ確率は 0.5 e^(−1)。期間が `window` 秒なら、そこまで待つ Item は 0.25 e^(−1) × `window` 件。
    /// 10 秒で約 0.92 件、11 秒で約 1.01 件。
    #[test]
    fn 境界値_期間が10秒と11秒_なら_観測どおりの_met_と_not_met() {
        let spec = || queue(1.0, 0.5, 2.0, 2.0);
        assert_eq!(
            judged(spec(), availability(0.0, 10.0)),
            (SEEN, Verdict::Met)
        );
        let (observed, verdict) = judged(spec(), availability(0.0, 11.0));
        assert_eq!(verdict, Verdict::NotMet);
        let Some(Unsteady::Tips { waits }) = unsteady(&observed) else {
            panic!("そこまで待つ件数で答える: {observed:?}");
        };
        close(waits, 0.25 * E_1 * 11.0);
    }

    /// 毎秒 0.49 件なら、全部が再送されても毎秒 0.98 件で、処理能力より小さい。待ち行列は、伸びても減る。
    #[test]
    fn 境界値_全部が再送された負荷が処理能力と同じと少し下_なら_not_met_と観測どおりの_met() {
        let slo = || availability(0.0, 1_000_000.0);
        let (_, verdict) = judged(queue(1.0, 0.5, 2.0, 2.0), slo());
        assert_eq!(verdict, Verdict::NotMet);
        assert_eq!(
            judged(queue(1.0, 0.49, 2.0, 2.0), slo()),
            (SEEN, Verdict::Met)
        );
    }
}

mod 閾値以内に成功する割合の上限が目標に届かなければ_latency_を満たさないと答える {
    use slo_assess::{Finding, Observed, Unsteady, Verdict};
    use slo_model::Load;
    use slo_model::unvalidated as raw;

    use super::{E_1, close, only, queue, unsteady};
    use crate::setup::{CRASH, counts, failing, findings_in, open, scene, slo_finding, within};

    fn latency(spec: raw::Spec, threshold: f64, objective: f64) -> Finding {
        let slo = raw::Slo::Latency {
            threshold,
            objective,
        };
        // 観測では、8 件がどれも閾値以内に成功した。
        let run = open(within(counts(8, 8), &[8]), None);
        slo_finding(findings_in(spec, slo, vec![scene(Load::Normal)], &[run]))
    }

    const SEEN: Observed = Observed::Within {
        succeeded: 8,
        arrivals: 8,
    };

    fn bound(finding: &Finding) -> f64 {
        assert_eq!(finding.verdict, Verdict::NotMet);
        match unsteady(&only(finding)) {
            Some(Unsteady::Slow { within }) => within,
            other => panic!("割合の上限で答える: {other:?}"),
        }
    }

    /// 枠 1 個、毎秒 0.5 件。2 秒以内に終わる割合は 1 − e^(−1) で、約 63.21%。
    #[test]
    fn 境界値_目標が63パーセントと64パーセント_なら_観測どおりの_met_と_not_met() {
        let spec = || queue(1.0, 0.5, 2.0, 2.0);
        let met = latency(spec(), 2.0, 0.63);
        assert_eq!((only(&met), met.verdict), (SEEN, Verdict::Met));
        close(bound(&latency(spec(), 2.0, 0.64)), 1.0 - E_1);
    }

    /// 目標が 100% で、上限もちょうど 100% なら、式は何も言わない。閾値が長いと、終わらない割合は 0 になる。
    #[test]
    fn 境界値_割合の上限が目標とちょうど同じ_なら_観測どおりの_met() {
        let finding = latency(queue(1.0, 0.5, 2.0, 1_000_000.0), 1_000_000.0, 1.0);
        assert_eq!((only(&finding), finding.verdict), (SEEN, Verdict::Met));
    }

    /// 再送があって、閾値が timeout より遅ければ、再送が閾値以内に成功しうる。式では押さえられないので、何も言わない。
    /// 再送がなければ、timeout までに終わった分しか成功しない。timeout の 2 秒で数える。
    #[test]
    fn デシジョンテーブル_閾値が_timeout_より遅くて再送があるとない_なら_観測どおりと_timeout_で数えた上限()
     {
        let retried = latency(queue(1.0, 0.5, 2.0, 2.0), 3.0, 0.99);
        assert_eq!((only(&retried), retried.verdict), (SEEN, Verdict::Met));
        close(
            bound(&latency(queue(1.0, 0.5, 1.0, 2.0), 3.0, 0.99)),
            1.0 - E_1,
        );
    }

    /// 障害のある場面は、これまでどおり、割合を見せるだけで判定に使わない (ADR-0030)。
    #[test]
    fn 同値分割_障害のある場面_なら_観測を見せて判定に使わない() {
        let slo = raw::Slo::Latency {
            threshold: 2.0,
            objective: 0.99,
        };
        let run = open(within(counts(8, 8), &[8]), None);
        let scenes = vec![failing(Load::Normal, CRASH, 60.0)];
        let mut spec = queue(2.0, 0.5, 2.0, 2.0);
        spec.faults.processor_crashes = 1.0;
        let finding = slo_finding(findings_in(spec, slo, scenes, &[run]));
        assert_eq!(only(&finding), SEEN);
        assert_eq!(crate::setup::scene_verdicts(&finding), [None]);
    }
}

mod 式が使えない構成には何も言わない {
    use slo_assess::Verdict;
    use slo_model::unvalidated as raw;

    use super::{SEEN, availability, judged, queue};

    /// どれも、処理時間が指数分布で、送信からの timeout なら「満たさない」と答える構成である。
    #[test]
    fn デシジョンテーブル_処理時間が固定と処理開始からの_timeout_と枠が100万個より多い_なら_観測どおりの_met()
     {
        let slo = || availability(0.99, 1_000_000.0);
        let (_, verdict) = judged(queue(1.0, 0.5, 1.0, 2.0), slo());
        assert_eq!(verdict, Verdict::NotMet);

        let mut fixed = queue(1.0, 0.5, 1.0, 2.0);
        fixed.stage.pool.service = raw::ServiceTime::Fixed(1.0);
        assert_eq!(judged(fixed, slo()), (SEEN, Verdict::Met));

        let mut visibility = queue(1.0, 0.5, 1.0, 2.0);
        visibility.stage.delivery.redelivery = raw::Redelivery::Visibility { timeout: 2.0 };
        assert_eq!(judged(visibility, slo()), (SEEN, Verdict::Met));
    }

    /// 枠が 100 万個なら数える。それより多ければ数えない。1 台が 1,000 件ずつ処理するので、1,000 台で 100 万個、1,001 台で 100 万 1,000 個。
    /// 負荷は処理能力のすぐ下で、timeout は 0.001 秒。処理は平均 100 秒かかるので、ほとんどの Item が timeout までに終わらない。
    #[test]
    fn 境界値_枠が100万個と100万1000個_なら_not_met_と観測どおりの_met() {
        let slo = || availability(0.99, 1_000.0);
        let spec = |replicas: f64| {
            let mut spec = queue(replicas, 9_999.0, 1.0, 0.001);
            spec.stage.pool.concurrency = 1_000.0;
            spec.stage.pool.service = raw::ServiceTime::Exponential { mean: 100.0 };
            spec
        };
        let (_, verdict) = judged(spec(1_000.0), slo());
        assert_eq!(verdict, Verdict::NotMet);
        assert_eq!(judged(spec(1_001.0), slo()), (SEEN, Verdict::Met));
    }
}

mod 観測が満たさないと言う場面は観測を見せる {
    use slo_assess::{Observed, Verdict};
    use slo_model::Load;

    use super::{availability, only, queue};
    use crate::setup::{findings_in, scene, slo_finding, steady};

    /// 8 件のうち 4 件が失敗した。予算は 1% なので、観測だけで満たさない。式の答えで置き換えない。
    #[test]
    fn 同値分割_観測の失敗が予算を超える_なら_観測を見せて_not_met() {
        let spec = queue(1.0, 0.5, 1.0, 2.0);
        let scenes = vec![scene(Load::Normal)];
        let slo = availability(0.99, 1_000.0);
        let finding = slo_finding(findings_in(spec, slo, scenes, &[steady(8, 4)]));
        let seen = Observed::Steady {
            failed: 4,
            arrivals: 8,
        };
        assert_eq!((only(&finding), finding.verdict), (seen, Verdict::NotMet));
    }

    /// 何も到着しなかった場面は、観測では判定できない。式が満たさないと言えば、満たさない。
    #[test]
    fn 同値分割_到着が0件の観測_なら_式の答えで_not_met() {
        let spec = queue(1.0, 0.5, 1.0, 2.0);
        let scenes = vec![scene(Load::Normal)];
        let slo = availability(0.99, 1_000.0);
        let finding = slo_finding(findings_in(spec, slo, scenes, &[steady(0, 0)]));
        assert!(matches!(only(&finding), Observed::Unsteady(_)));
        assert_eq!(finding.verdict, Verdict::NotMet);
    }
}

mod 長く続くと満たせない場面があれば_見積もりは上限がないと答える {
    use slo_assess::{Estimate, Verdict};
    use slo_model::Load;
    use slo_model::unvalidated as raw;

    use super::{availability, queue, quiet};
    use crate::setup::{
        CRASH, NORMAL, STORE, estimates, failing, findings_in, incident, recovered, scene,
        slo_finding,
    };

    /// 1 年に 1 回の頻度。0 でなければ、その障害を数える。
    fn rates(crashes: f64, store_failures: f64) -> Option<raw::FaultsPerYear> {
        Some(raw::FaultsPerYear {
            processor_crashes: crashes,
            store_failures,
        })
    }

    /// 枠 2 個、毎秒 0.5 件、再送なし、timeout 2 秒。予算は 20%。
    /// 止まる前は、終わらない割合が約 15.2% で、予算に入る。1 台が止まると約 36.8% で、予算を超える。
    fn estimate(
        rates: Option<raw::FaultsPerYear>,
        scenes: Vec<raw::Scenario>,
    ) -> Vec<(Estimate, Verdict)> {
        let mut spec = queue(2.0, 0.5, 1.0, 2.0);
        spec.faults_per_year = rates;
        let runs: Vec<_> = scenes
            .iter()
            .map(|scene| {
                if scene.faults.is_empty() {
                    quiet()
                } else {
                    incident(8, 0, recovered(0.0, 0))
                }
            })
            .collect();
        let finding = slo_finding(findings_in(spec, availability(0.8, 1_000.0), scenes, &runs));
        estimates(&finding)
            .into_iter()
            .map(|(basis, estimate, verdict)| {
                assert_eq!(basis, NORMAL);
                (estimate, verdict)
            })
            .collect()
    }

    fn scenes() -> Vec<raw::Scenario> {
        vec![
            scene(Load::Normal),
            failing(Load::Normal, CRASH, 60.0),
            failing(Load::Normal, STORE, 60.0),
        ]
    }

    #[test]
    fn デシジョンテーブル_停止の頻度が1回と0回_なら_上限がないと_損失0件の見込み() {
        assert_eq!(
            estimate(rates(1.0, 1.0), scenes()),
            [(Estimate::Unbounded, Verdict::NotMet)]
        );
        // 停止を数えなければ、止まったあとの構成は、見積もりに入らない。
        let [(Estimate::Expected { failures, .. }, verdict)] =
            estimate(rates(0.0, 1.0), scenes())[..]
        else {
            panic!("件数で答える");
        };
        assert_eq!((failures, verdict), (0.0, Verdict::Met));
    }

    /// 予算を 10% にすると、止まる前の構成でも、終わらない割合 (約 15.2%) が予算を超える。障害の頻度がどちらも 0 でも、上限がない。
    #[test]
    fn 同値分割_障害のない場面が長く続くと満たせない_なら_頻度が0でも上限がない() {
        let mut spec = queue(2.0, 0.5, 1.0, 2.0);
        spec.faults_per_year = rates(0.0, 0.0);
        let scenes = vec![scene(Load::Normal)];
        let slo = availability(0.9, 1_000.0);
        let finding = slo_finding(findings_in(spec, slo, scenes, &[quiet()]));
        assert_eq!(
            estimates(&finding),
            [(NORMAL, Estimate::Unbounded, Verdict::NotMet)]
        );
    }
}
