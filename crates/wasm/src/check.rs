use slo_check::{ITEMS, StateLimit};

use crate::dto::CheckResponse;
use crate::parse_spec::parse;

pub fn check(json: &str) -> String {
    let response = match parse(json) {
        Ok(spec) => CheckResponse::Ok {
            value: slo_check::check(
                &spec.stage(),
                spec.faults(),
                ITEMS,
                StateLimit::browser(spec.stage().pool().replicas()),
            )
            .into(),
        },
        Err(error) => CheckResponse::Err { error },
    };
    // 書き出しが失敗するのは、文字列でない key を持つ map だけである。CheckResponse は map を持たない。
    serde_json::to_string(&response).unwrap_or_default()
}
