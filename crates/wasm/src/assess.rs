use slo_assess::Limits;

use crate::dto::{AssessRequest, AssessResponse, Finding, ParseError};
use crate::parse_spec::{read, validated};

fn run(json: &str) -> Result<Vec<Finding>, ParseError> {
    let AssessRequest { spec, seed } = read(json)?;
    let spec = validated(spec)?;
    let findings = slo_assess::assess(&spec, seed, Limits::browser(&spec));
    Ok(findings.iter().map(Into::into).collect())
}

pub fn assess(json: &str) -> String {
    let response = match run(json) {
        Ok(value) => AssessResponse::Ok { value },
        Err(error) => AssessResponse::Err { error },
    };
    // 書き出しが失敗するのは、文字列でない key を持つ map だけである。AssessResponse は map を持たない。
    serde_json::to_string(&response).unwrap_or_default()
}
