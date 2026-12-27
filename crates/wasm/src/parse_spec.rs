use serde_json::error::Category;
use slo_model::{Spec, validate};

use crate::dto::{self, ParseError, SpecResponse};

pub(crate) fn parse(json: &str) -> Result<Spec, ParseError> {
    let spec: dto::Spec = serde_json::from_str(json).map_err(|error| match error.classify() {
        Category::Data => ParseError::WrongShape,
        Category::Io | Category::Syntax | Category::Eof => ParseError::InvalidJson,
    })?;
    validate(&spec.into()).map_err(|errors| ParseError::Invalid {
        errors: errors.into_iter().map(Into::into).collect(),
    })
}

pub fn parse_spec(json: &str) -> String {
    let response = match parse(json) {
        Ok(spec) => SpecResponse::Ok {
            value: Box::new(dto::Spec::from(&spec)),
        },
        Err(error) => SpecResponse::Err { error },
    };
    // 書き出しが失敗するのは、文字列でない key を持つ map だけである。SpecResponse は map を持たない。
    serde_json::to_string(&response).unwrap_or_default()
}
