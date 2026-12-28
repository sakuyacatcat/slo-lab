use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{CheckOutcome, Completion, Load, Slo, Spec};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct AssessRequest {
    pub spec: Spec,
    pub seed: u32,
}

/// 1 つの要求についての所見。`evidence` は 1 つ以上ある。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct Finding {
    pub requirement: Requirement,
    pub verdict: Verdict,
    pub evidence: Vec<Evidence>,
    pub assumptions: Vec<Assumption>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Requirement {
    /// 二重書き込み禁止。
    NoDuplicateEffect,
    /// データ消失なし。
    NoLostAckedWork,
    /// 受理した仕事を障害で失わない構造。
    AlwaysCompletable,
    /// 処理役が止まったあとも、ピークの負荷を処理できる。
    Capacity,
    Slo {
        slo: Slo,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    Met,
    NotMet,
    /// 根拠が足りず、満たすとも満たさないとも言えない。
    Undetermined,
}

/// 場面 1 つの判定。所見の判定は、`notJudged` を除いたうちのいちばん悪いもの。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SceneVerdict {
    Met,
    NotMet,
    Undetermined,
    /// 観測を見せるだけで、判定に使わない場面。
    NotJudged,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Evidence {
    /// 構成から計算した値。
    Computed {
        quantity: Quantity,
        value: f64,
    },
    /// 1 つの seed で走らせた場面の観測。`scenario` は `Spec` の `scenarios` の添字。
    /// `verdict` は、この場面だけを見た判定。
    Simulated {
        scenario: u32,
        observed: Observed,
        verdict: SceneVerdict,
    },
    Checked {
        outcome: CheckOutcome,
    },
    /// 障害の頻度からの見積もり。構成に頻度が書いてあるときだけ出る。`basis` は、どの負荷のもとで数えたか。
    Estimated {
        basis: Basis,
        estimate: Estimate,
        verdict: Verdict,
    },
}

/// 見積もりの前提にした負荷。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Basis {
    /// 負荷がずっとこの値だとして数える。全量が始めにある構成では、1 回の実行。
    Load { load: Load },
    /// 通常とピークを、時間の割合で混ぜて数える。`peak_share` は、ピークが占める時間の割合。
    Mixed { peak_share: f64 },
}

/// 障害の頻度から見積もった、SLO の期間の失敗。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Estimate {
    /// 期間に失敗する見込みの件数と、エラーバジェットの件数と、失敗しない見込みの割合。
    Expected {
        failures: f64,
        budget: f64,
        availability: f64,
    },
    /// 1 回の実行が期限に間に合う確率の下からの見積もりと、目標の割合と、実行のあいだに障害が起きる見込みの回数。
    OnTime {
        on_time: f64,
        objective: f64,
        faults: f64,
    },
    /// 頻度が 0 でない障害のあと、失敗が収まらない。
    Unbounded,
    /// 頻度が 0 でない障害について、1 回の損失が分からない。
    Unknown,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Quantity {
    /// 処理役が `faults` の回数だけ止まったあとに、1 秒に処理できる件数。
    CapacityAfterCrashes,
    /// 期間のうち、止まっていてよい秒数。
    ErrorBudgetSeconds,
    /// 期間に到着する Item のうち、失敗してよい件数。
    ErrorBudgetItems { load: Load },
    /// 1 秒に処理できる件数から、全 Item が上限まで再送されたときに 1 秒に届く件数を引いた値。
    /// 0 以下なら、いちど溜まった待ち行列は減らない。
    RecoveryMargin { load: Load },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Observed {
    /// この要求を測れる結果がなかった。Item が 1 つも到着しなかった場面がこれにあたる。
    NotMeasured,
    /// 障害のない場面で、成功しなかった Item。
    Steady {
        failed: u32,
        arrivals: u32,
    },
    Incident {
        allowance: IncidentAllowance,
    },
    /// 到着した Item のうち、閾値以内に成功したもの。
    Within {
        succeeded: u32,
        arrivals: u32,
    },
    Completion {
        completion: Completion,
        /// `Sweep` の障害ごとに 1 つ、場面に書いた順。完了がいちばん遅くなった組の、障害の時刻。
        worst_fault_times: Vec<f64>,
    },
    /// 観測では失敗が見えなくても、この場面の構成が長く続くと、要求を満たせない。待ち行列の式で分かる。
    Unsteady {
        reason: Unsteady,
    },
    /// 2 回目からの書き込みの数。判定には使わない。
    Duplicates {
        count: u32,
    },
    /// ack のあとで書き込みが失われた Item の数。判定には使わない。
    Lost {
        count: u32,
    },
}

/// 場面の障害のあとに残る構成が、長く続いたときに、要求を満たせない理由。止まった処理役は戻らない。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Unsteady {
    /// 1 秒に到着する `rate` 件が、1 秒に処理できる `capacity` 件以上である。待ち行列が伸び続ける。
    Overloaded { rate: f64, capacity: f64 },
    /// 到着した Item のうち、少なくとも `share` が失敗する。timeout までに終わらないか、どの送信も timeout する。
    TimesOut { share: f64 },
    /// 全 Item が上限まで再送されると、負荷が処理能力以上になる。待ち時間がいちど timeout を超えると、回復しない。
    /// SLO の期間に、そこまで待つ Item が `waits` 件ある見込みである。
    Tips { waits: f64 },
    /// 到着した Item のうち、閾値以内に成功するのは、多くても `within` である。
    Slow { within: f64 },
}

/// この場面の障害を、SLO の期間に何回まで許容できるか。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum IncidentAllowance {
    /// 障害がなくても、失敗の割合がエラーバジェットを超える。
    BaselineOverBudget { failed: u32, arrivals: u32 },
    /// 障害のあと、上限まで走らせても失敗が収まらない。
    DoesNotRecover { observed_seconds: u32 },
    /// 障害の時刻より前に、実行の上限に届いた。
    FaultNotReached { observed_seconds: u32 },
    /// 障害のあと、回復を見届ける前に、到着の件数の上限に届いた。
    CutShort { observed_seconds: u32 },
    /// この障害は Item を失わない。
    Unlimited,
    /// 障害 1 回が `lost` 件を失い、期間に `times` 回まで入る。`recovered_after` は障害から回復までの秒数。
    AtMost {
        times: u32,
        lost: u32,
        recovered_after: f64,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct Assumption {
    pub kind: AssumptionKind,
    pub tested: Tested,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AssumptionKind {
    /// timeout は、その Item の attempt がすべて失われたときだけ起きる。
    TimelyTimeouts,
    /// 障害と障害のあいだに、構成が元に戻る。
    RestoredBetweenIncidents,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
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
