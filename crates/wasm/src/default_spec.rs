use slo_model::{Spec, SpecError};

use crate::dto::{self, ParseError, SpecResponse};

/// テンプレートが作った構成を、`parse_spec` と同じ形の応答にする。
fn respond(spec: Result<Spec, Vec<SpecError>>) -> String {
    let response = match spec {
        Ok(spec) => SpecResponse::Ok {
            value: Box::new(dto::Spec::from(&spec)),
        },
        Err(errors) => SpecResponse::Err {
            error: ParseError::Invalid {
                errors: errors.into_iter().map(Into::into).collect(),
            },
        },
    };
    // 書き出しが失敗するのは、文字列でない key を持つ map だけである。SpecResponse は map を持たない。
    serde_json::to_string(&response).unwrap_or_default()
}

pub fn default_web_spec() -> String {
    respond(slo_template::default_web())
}
