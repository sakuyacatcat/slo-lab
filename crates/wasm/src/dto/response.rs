use serde::Serialize;
use ts_rs::TS;

use super::{BatchInput, CheckOutcomes, Fault, Finding, Simulated, Spec};

/// `web/src/domain/result.ts` の `Result` と同じ形。
#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SpecResponse {
    Ok { value: Box<Spec> },
    Err { error: ParseError },
}

/// `web/src/domain/result.ts` の `Result` と同じ形。
#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BatchResponse {
    Ok { value: Box<Batch> },
    Err { error: ParseError },
}

/// batch テンプレートの入力と、そこから作った構成。
#[derive(Serialize, TS)]
pub struct Batch {
    /// 読んだ入力。整数に等しい個数は、整数で書き出す。
    pub input: BatchInput,
    pub spec: Spec,
}

/// `web/src/domain/result.ts` の `Result` と同じ形。
#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CheckResponse {
    Ok { value: CheckOutcomes },
    Err { error: ParseError },
}

/// `web/src/domain/result.ts` の `Result` と同じ形。`value` は、`Spec` の `scenarios` と同じ順。
#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SimulateResponse {
    Ok { value: Vec<Simulated> },
    Err { error: ParseError },
}

/// `web/src/domain/result.ts` の `Result` と同じ形。`value` は、3 つの性質、処理能力、`Spec` の `slos` の順。
#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AssessResponse {
    Ok { value: Vec<Finding> },
    Err { error: ParseError },
}

#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ParseError {
    InvalidJson,
    WrongShape,
    Invalid { errors: Vec<SpecError> },
}

#[derive(Serialize, TS)]
pub struct SpecError {
    /// 項目の場所。`scenarios[2].faults[0].at` の形をしている。
    /// batch テンプレートの入力を断ったときは、`BatchInput` の field の名前である。
    pub path: String,
    pub violation: Violation,
}

#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Violation {
    OutOfRange {
        expected: ValueType,
    },
    Zero,
    PeakBelowNormal,
    WorkloadMismatch,
    FaultsExceedBounds {
        fault: Fault,
    },
    NoScenario,
    /// batch の checkpoint の間隔が、Worker 1 台の担当分を超える。
    ExceedsShare,
    /// 場面が多すぎる。
    TooManyScenarios,
    /// 1 つの場面で、時刻を変えて試す組が多すぎる。
    TooManySweepRuns,
    /// 始めに全量がある構成で、届ける回数が多すぎる。
    TooMuchWork,
    /// 障害の回数の上限が大きすぎる。種類ごとに 16 回まで。
    TooManyFaults,
    /// SLO が多すぎる。16 個まで。
    TooManySlos,
    /// この項目を知らない。書き間違えた項目を黙って捨てると、書いたつもりの値が使われない (ADR-0047)。
    UnknownField,
}

/// 値を断った型。
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ValueType {
    Seconds,
    Rate,
    Ratio,
    Count,
    Attempts,
    /// batch の records の数。1 以上 4,294,967,295 以下の整数。
    Records,
    /// 1 年あたりの回数。0 以上 1,000,000 以下。
    PerYear,
}
