use serde::{Deserialize, Serialize};
use serde_json::error::Category;
use ts_rs::TS;

#[derive(Deserialize, TS)]
pub struct EchoRequest {
    text: String,
    count: u32,
}

#[derive(Serialize, TS)]
#[ts(type = r#"number & { readonly __brand: "EchoCount" }"#)]
pub struct EchoCount(u32);

#[derive(Serialize, TS)]
pub struct Echo {
    text: String,
    count: EchoCount,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum EchoError {
    InvalidJson,
    WrongShape,
}

/// `web/src/domain/result.ts` の `Result` と同じ形。
#[derive(Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EchoResponse {
    Ok { value: Echo },
    Err { error: EchoError },
}

fn parse(request: &str) -> Result<EchoRequest, EchoError> {
    serde_json::from_str(request).map_err(|error| match error.classify() {
        Category::Data => EchoError::WrongShape,
        Category::Io | Category::Syntax | Category::Eof => EchoError::InvalidJson,
    })
}

pub fn echo(request: &str) -> String {
    let response = match parse(request) {
        Ok(EchoRequest { text, count }) => EchoResponse::Ok {
            value: Echo {
                text,
                count: EchoCount(count),
            },
        },
        Err(error) => EchoResponse::Err { error },
    };
    // 書き出しが失敗するのは、文字列でない key を持つ map だけである。EchoResponse は map を持たない。
    serde_json::to_string(&response).unwrap_or_default()
}
