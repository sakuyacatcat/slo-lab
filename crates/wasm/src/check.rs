use std::num::NonZeroU32;

use slo_check::StateLimit;

use crate::dto::CheckResponse;
use crate::parse_spec::parse;

/// 設計は、Item 1 個で調べると決めている。
const ITEMS: NonZeroU32 = NonZeroU32::MIN;

pub fn check(json: &str) -> String {
    let response = match parse(json) {
        Ok(spec) => CheckResponse::Ok {
            value: slo_check::check(&spec.stage(), spec.faults(), ITEMS, StateLimit::BROWSER)
                .into(),
        },
        Err(error) => CheckResponse::Err { error },
    };
    // 書き出しが失敗するのは、文字列でない key を持つ map だけである。CheckResponse は map を持たない。
    serde_json::to_string(&response).unwrap_or_default()
}
