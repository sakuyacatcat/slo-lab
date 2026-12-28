use std::iter;

use slo_check::CheckOutcome;
use slo_model::{Load, Seconds, Slo};
use slo_sim::Completion;

/// 1 つの要求についての所見。根拠を 1 つ以上持つ。
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub requirement: Requirement,
    pub verdict: Verdict,
    pub evidence: NonEmpty<Evidence>,
    pub assumptions: Vec<Assumption>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Requirement {
    /// 二重書き込み禁止。
    NoDuplicateEffect,
    /// データ消失なし。
    NoLostAckedWork,
    /// 受理した仕事を障害で失わない構造。
    AlwaysCompletable,
    /// 処理役が止まったあとも、ピークの負荷を処理できる。到着が続く workload にだけある。
    Capacity,
    Slo(Slo),
}

/// 悪い順に大きい。いくつかの判定をまとめるときは、最大を採る。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Met,
    /// 根拠が足りず、満たすとも満たさないとも言えない。
    Undetermined,
    NotMet,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Evidence {
    /// 構成から計算した値。有限の数だけが入る。
    Computed {
        quantity: Quantity,
        value: f64,
    },
    /// 1 つの seed で走らせた場面の観測。`scenario` は `Spec` の `scenarios` の添字。
    /// `verdict` は、この場面だけを見た判定。所見の判定は、場面の判定のうちいちばん悪いもの。
    /// `None` は、観測を見せるだけで、判定に使わない場面。
    Simulated {
        scenario: u32,
        observed: Observed,
        verdict: Option<Verdict>,
    },
    Checked(CheckOutcome),
    /// 障害の頻度からの見積もり (ADR-0046)。構成に頻度が書いてあるときだけ出る。
    /// `basis` は、どの負荷のもとで数えたか。場面の判定と同じく、所見の判定に入る。
    Estimated {
        basis: Basis,
        estimate: Estimate,
        verdict: Verdict,
    },
}

/// 見積もりの前提にした負荷。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Basis {
    /// 負荷がずっとこの値だとして数える。全量が始めにある構成では、1 回の実行。
    Load(Load),
    /// 通常とピークを、時間の割合で混ぜて数える。`peak_share` は、ピークが占める時間の割合 (ADR-0049)。
    Mixed { peak_share: f64 },
}

/// 障害の頻度から見積もった、SLO の期間の失敗。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Estimate {
    /// 期間に失敗する見込みの件数 `failures` を、エラーバジェット `budget` と比べられる。どの数も有限である。
    ///
    /// `failures` は、障害がなくても失敗する分と、障害の種類ごとの「期間に起きる見込みの回数 × 1 回の損失」の和。
    /// `availability` は、期間に到着する件数のうち、失敗しない見込みの割合。
    Expected {
        failures: f64,
        budget: f64,
        availability: f64,
    },
    /// 1 回の実行が期限に間に合う確率の、下からの見積もり `on_time` を、目標 `objective` と比べられる (ADR-0048)。
    ///
    /// `faults` は、実行の始めから期限までに、障害が起きる見込みの回数。その間に 2 回以上起きる実行は、間に合わないものとして数える (ADR-0057)。
    OnTime {
        on_time: f64,
        objective: f64,
        faults: f64,
    },
    /// 頻度が 0 でない障害のあと、失敗が収まらない。見込みの失敗に上限がない。
    Unbounded,
    /// 頻度が 0 でない障害について、1 回の損失が分からない。その障害だけを起こす場面がないか、測りきれなかった。
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quantity {
    /// 処理役が `FaultBounds` の回数だけ止まったあとに、1 秒に処理できる件数。
    CapacityAfterCrashes,
    /// 期間のうち、止まっていてよい秒数。
    ErrorBudgetSeconds,
    /// 期間に到着する Item のうち、失敗してよい件数。
    ErrorBudgetItems { load: Load },
    /// 1 秒に処理できる件数から、全 Item が上限まで再送されたときに 1 秒に届く件数を引いた値。
    /// 0 以下なら、いちど溜まった待ち行列は減らない。
    RecoveryMargin { load: Load },
}

/// 場面 1 つから読んだこと。
#[derive(Clone, Debug, PartialEq)]
pub enum Observed {
    /// この要求を測れる結果がなかった。Item が 1 つも到着しなかった場面がこれにあたる。
    NotMeasured,
    /// 障害のない場面で、成功しなかった Item。
    Steady {
        failed: u32,
        arrivals: u32,
    },
    Incident(IncidentAllowance),
    /// 到着した Item のうち、閾値以内に成功したもの。
    Within {
        succeeded: u32,
        arrivals: u32,
    },
    Completion {
        completion: Completion,
        /// `Sweep` の障害ごとに 1 つ、場面に書いた順。完了がいちばん遅くなった組の、障害の時刻。
        /// `Sweep` がなければ空 (ADR-0034)。
        worst_fault_times: Vec<Seconds>,
    },
    /// 観測では失敗が見えなくても、この場面の構成が長く続くと、要求を満たせない。待ち行列の式で分かる (ADR-0052)。
    Unsteady(Unsteady),
    /// 2 回目からの書き込みの数。1 つの Item が 5 回書き込まれたら 4。見せるだけで、判定には使わない (ADR-0035)。
    Duplicates(u32),
    /// ack のあとで書き込みが失われた Item の数。見せるだけで、判定には使わない (ADR-0035)。
    Lost(u32),
}

/// 場面の障害のあとに残る構成が、長く続いたときに、要求を満たせない理由 (ADR-0052)。
///
/// 止まった処理役は戻らない。場面の停止のあとに残る処理役と、その場面の負荷で数える。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unsteady {
    /// 1 秒に到着する `rate` 件が、1 秒に処理できる `capacity` 件以上である。待ち行列が伸び続ける。
    Overloaded { rate: f64, capacity: f64 },
    /// 到着した Item のうち、少なくとも `share` が失敗する。エラーバジェットの割合を超える。
    ///
    /// 再送がなければ、timeout までに終わらない割合である。再送があれば、どの送信も timeout するほど長く待たされる割合である。
    /// 処理時間が指数分布で再送がなければ、ちょうどの値。そのほかは、下限である (ADR-0061)。
    TimesOut { share: f64 },
    /// 全 Item が上限まで再送されると、負荷が処理能力以上になる構成である。待ち時間がいちど timeout を超えると、回復しない。
    /// SLO の期間に、そこまで待つ Item が `waits` 件ある見込みで、1 件以上である。
    Tips { waits: f64 },
    /// 到着した Item のうち、閾値以内に成功するのは、多くても `within` である。目標の割合に届かない。
    Slow { within: f64 },
}

/// この場面の障害を、SLO の期間に何回まで許容できるか。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IncidentAllowance {
    /// 障害がなくても、失敗の割合がエラーバジェットを超える。障害の損失は切り分けられない。
    BaselineOverBudget { failed: u32, arrivals: u32 },
    /// 障害のあと、上限まで走らせても失敗が収まらない。
    DoesNotRecover { observed_seconds: u32 },
    /// 障害の時刻より前に、実行の上限に届いた。
    FaultNotReached { observed_seconds: u32 },
    /// 障害のあと、回復を見届ける前に、到着の件数の上限に届いた (ADR-0038)。
    CutShort { observed_seconds: u32 },
    /// この障害は Item を失わない。
    Unlimited,
    /// 障害 1 回が `lost` 件を失う。障害がなくても失敗する分を引いた残りの予算に、`times` 回まで入る。
    AtMost {
        times: u32,
        lost: u32,
        recovered_after: Seconds,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Assumption {
    pub kind: AssumptionKind,
    pub tested: Tested,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AssumptionKind {
    /// timeout は、その Item の attempt がすべて失われたときだけ起きる。`AlwaysCompletable` はこのもとで調べる。
    TimelyTimeouts,
    /// 障害と障害のあいだに、構成が元に戻る。`IncidentAllowance::AtMost` の回数と、`Estimate` の見込みの失敗は、このもとで数える。
    RestoredBetweenIncidents,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tested {
    NotTested,
    /// 走らせたどの場面でも破れなかった。
    Held,
    /// `scenario` は `Spec` の `scenarios` の添字。
    Broken {
        times: u32,
        scenario: u32,
    },
}

/// 1 つ以上の要素の並び。
///
/// ```
/// use slo_assess::NonEmpty;
/// assert_eq!(NonEmpty::new(1, vec![2]).iter().count(), 2);
/// assert_eq!(NonEmpty::<u8>::from_vec(Vec::new()), None);
/// ```
///
/// 空の並びは組み立てられない。
///
/// ```compile_fail,E0451
/// use slo_assess::NonEmpty;
/// NonEmpty { first: 1, rest: Vec::new() };
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct NonEmpty<T> {
    first: T,
    rest: Vec<T>,
}

impl<T> NonEmpty<T> {
    pub fn new(first: T, rest: Vec<T>) -> NonEmpty<T> {
        NonEmpty { first, rest }
    }

    /// 空なら `None`。
    pub fn from_vec(items: Vec<T>) -> Option<NonEmpty<T>> {
        let mut items = items.into_iter();
        let first = items.next()?;
        Some(NonEmpty {
            first,
            rest: items.collect(),
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        iter::once(&self.first).chain(&self.rest)
    }
}
