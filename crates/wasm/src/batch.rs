use slo_template::{BatchWords, BatchWordsError, batch_from_words, default_batch};

use crate::dto::{self, Batch, BatchResponse, ParseError};
use crate::parse_spec::read;

/// batch テンプレートの入力から `Spec` を作り、読んだ入力と一緒に返す。
///
/// 入力の項目を断ったときの誤りの場所は、`BatchInput` の field の名前になる。
/// 項目がどれも読めて、作った `Spec` が検証を通らないときは、`Spec` の中の場所になる。
pub fn batch_spec(json: &str) -> String {
    respond(read::<dto::BatchInput>(json).and_then(|input| built(input.into())))
}

/// 画面を開いた直後に出す batch の入力と、その構成。
pub fn default_batch_spec() -> String {
    respond(built(default_batch()))
}

fn built(words: BatchWords) -> Result<Batch, ParseError> {
    let spec = batch_from_words(&words).map_err(|error| ParseError::Invalid {
        errors: match error {
            BatchWordsError::Fields(problems) => problems.into_iter().map(Into::into).collect(),
            BatchWordsError::Spec(errors) => errors.into_iter().map(Into::into).collect(),
        },
    })?;
    Ok(Batch {
        input: words.into(),
        spec: dto::Spec::from(&spec),
    })
}

fn respond(batch: Result<Batch, ParseError>) -> String {
    let response = match batch {
        Ok(batch) => BatchResponse::Ok {
            value: Box::new(batch),
        },
        Err(error) => BatchResponse::Err { error },
    };
    // 書き出しが失敗するのは、文字列でない key を持つ map だけである。BatchResponse は map を持たない。
    serde_json::to_string(&response).unwrap_or_default()
}
