use slo_sim::RunLimit;

use crate::dto::{ParseError, SimulateRequest, SimulateResponse, Simulated};
use crate::parse_spec::{read, validated, with_unknown};

fn run(json: &str) -> Result<Vec<Simulated>, ParseError> {
    let (SimulateRequest { spec, seed }, unknown) = read(json)?;
    let spec = with_unknown(unknown, validated(spec))?;
    let limit = RunLimit::browser(spec.stage().delivery().max_attempts());
    let simulated = slo_sim::simulate(&spec, seed, limit);
    Ok(simulated.into_iter().map(Into::into).collect())
}

pub fn simulate(json: &str) -> String {
    let response = match run(json) {
        Ok(value) => SimulateResponse::Ok { value },
        Err(error) => SimulateResponse::Err { error },
    };
    // 書き出しが失敗するのは、文字列でない key を持つ map だけである。SimulateResponse は map を持たない。
    serde_json::to_string(&response).unwrap_or_default()
}
