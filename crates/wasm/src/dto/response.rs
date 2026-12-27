use serde::Serialize;
use ts_rs::TS;

use super::{CheckOutcomes, Fault, Finding, Simulated, Spec};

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
    pub path: String,
    pub violation: Violation,
}

#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Violation {
    OutOfRange { expected: ValueType },
    Zero,
    PeakBelowNormal,
    WorkloadMismatch,
    FaultsExceedBounds { fault: Fault },
    NoScenario,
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
}
