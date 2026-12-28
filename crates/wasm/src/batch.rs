use slo_template::{BatchWordsError, batch_from_words, default_batch};

use crate::dto::{self, Batch, BatchResponse, Number, ParseError};
use crate::parse_spec::{read, with_unknown};

/// batch テンプレートの入力から `Spec` を作り、読んだ入力と一緒に返す。
///
/// 入力の項目を断ったときの誤りの場所は、`BatchInput` の field の名前になる。
/// 項目がどれも読めて、作った `Spec` が検証を通らないときは、`Spec` の中の場所になる。
pub fn batch_spec(json: &str) -> String {
    respond(
        read::<dto::BatchInput>(json)
            .and_then(|(input, unknown)| with_unknown(unknown, built(input))),
    )
}

/// 画面を開いた直後に出す batch の入力と、その構成。
pub fn default_batch_spec() -> String {
    let words = default_batch();
    respond(built(dto::BatchInput {
        records: words.records.into(),
        workers: words.workers.into(),
        records_per_second: words.records_per_second,
        checkpoint_interval: words.checkpoint_interval.map(Number::from),
        start: words.start,
        deadline: words.deadline,
        visibility_timeout: words.visibility_timeout,
        max_attempts: words.max_attempts.into(),
        idempotent_write: words.idempotent_write,
        ack_before_write: words.ack_before_write,
        varying_service: words.varying_service,
        scenarios: None,
        faults: None,
        on_time: None,
        faults_per_year: None,
    }))
}

/// 応答の入力には、場面と障害の回数の上限をいつも書く。書かなかった入力には、テンプレートが決めたものを写す。
/// 画面は、応答の入力から入力欄を作る。
fn built(input: dto::BatchInput) -> Result<Batch, ParseError> {
    let spec = batch_from_words(&input.clone().into()).map_err(|error| ParseError::Invalid {
        errors: match error {
            BatchWordsError::Fields(problems) => problems.into_iter().map(Into::into).collect(),
            BatchWordsError::Spec(errors) => errors.into_iter().map(Into::into).collect(),
        },
    })?;
    let spec = dto::Spec::from(&spec);
    Ok(Batch {
        input: dto::BatchInput {
            scenarios: Some(spec.scenarios.clone()),
            faults: Some(spec.faults.clone()),
            ..input
        },
        spec,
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
