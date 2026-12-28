use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use serde_json::error::Category;
use slo_model::{Spec, validate};

use crate::dto::{self, ParseError, SpecError, SpecResponse, Violation};

/// JSON から読む入力。
pub(crate) trait Input: DeserializeOwned + Serialize {
    /// 知らない項目の場所から省く、先頭の部分。依頼は、構成を `spec` の下に持つ。誤りの場所は、構成の中から数える。
    const PREFIX: &'static str = "";

    /// 書かなくてもよく、書かなければ書き出さない項目。`null` と書いてあっても、知らない項目にしない。
    /// 並びの中の項目は、添字を除いて `slos[].on_time` の形で書く。
    const OPTIONAL: &'static [&'static str] = &[];
}

impl Input for dto::Spec {
    const OPTIONAL: &'static [&'static str] = &["faults_per_year", "peak_share", "slos[].on_time"];
}

impl Input for dto::BatchInput {
    const OPTIONAL: &'static [&'static str] = &["on_time", "faults_per_year"];
}

impl Input for dto::AssessRequest {
    const PREFIX: &'static str = "spec.";
    const OPTIONAL: &'static [&'static str] = <dto::Spec as Input>::OPTIONAL;
}

impl Input for dto::SimulateRequest {
    const PREFIX: &'static str = "spec.";
    const OPTIONAL: &'static [&'static str] = <dto::Spec as Input>::OPTIONAL;
}

/// 読んだ値と、入力にあった知らない項目 (ADR-0047)。知らない項目は、検証の誤りと一緒に返す。
pub(crate) fn read<T: Input>(json: &str) -> Result<(T, Vec<SpecError>), ParseError> {
    let value: T = serde_json::from_str(json).map_err(|error| match error.classify() {
        Category::Data => ParseError::WrongShape,
        Category::Io | Category::Syntax | Category::Eof => ParseError::InvalidJson,
    })?;
    let unknown = unknown_fields(json, &value);
    Ok((value, unknown))
}

/// 入力に書いてあるのに、読んだ値には現れない項目の場所。項目の名前の順に並ぶ。
///
/// 読んだ値を JSON に書き戻し、入力と突き合わせる。読むときに捨てた項目は、書き戻した JSON にない。
/// 項目の一覧を別に持たないので、型に項目を足しても、ここを直さなくてよい。
fn unknown_fields<T: Input>(json: &str, value: &T) -> Vec<SpecError> {
    // どちらも、上の `from_str` が通った入力では失敗しない。
    let (Ok(written), Ok(read)) = (
        serde_json::from_str::<Value>(json),
        serde_json::to_value(value),
    ) else {
        return Vec::new();
    };
    let mut paths = Vec::new();
    collect_unknown(&written, &read, "", &mut paths);
    paths
        .into_iter()
        .map(|path| {
            path.strip_prefix(T::PREFIX)
                .map_or(path.clone(), str::to_owned)
        })
        .filter(|path| !T::OPTIONAL.contains(&without_indices(path).as_str()))
        .map(|path| SpecError {
            path,
            violation: Violation::UnknownField,
        })
        .collect()
}

/// 場所から、並びの添字を除く。`slos[0].on_time` は `slos[].on_time` になる。
fn without_indices(path: &str) -> String {
    path.chars()
        .filter(|letter| !letter.is_ascii_digit())
        .collect()
}

/// `written` にあって `read` にない項目の場所を、`paths` に足す。場所は `scenarios[2].faults[0].at` の形で書く。
fn collect_unknown(written: &Value, read: &Value, here: &str, paths: &mut Vec<String>) {
    match (written, read) {
        (Value::Object(written), Value::Object(read)) => {
            for (key, value) in written {
                let path = if here.is_empty() {
                    key.clone()
                } else {
                    format!("{here}.{key}")
                };
                match read.get(key) {
                    Some(known) => collect_unknown(value, known, &path, paths),
                    None => paths.push(path),
                }
            }
        }
        (Value::Array(written), Value::Array(read)) => {
            for (index, (value, known)) in written.iter().zip(read).enumerate() {
                collect_unknown(value, known, &format!("{here}[{index}]"), paths);
            }
        }
        _ => {}
    }
}

/// 知らない項目の誤りを、あとの段の結果に足す。知らない項目があれば、あとの段が通っても断る。
pub(crate) fn with_unknown<T>(
    unknown: Vec<SpecError>,
    result: Result<T, ParseError>,
) -> Result<T, ParseError> {
    if unknown.is_empty() {
        return result;
    }
    let invalid = match result {
        Ok(_) => Vec::new(),
        Err(ParseError::Invalid { errors }) => errors,
        Err(other) => return Err(other),
    };
    Err(ParseError::Invalid {
        errors: unknown.into_iter().chain(invalid).collect(),
    })
}

pub(crate) fn validated(spec: dto::Spec) -> Result<Spec, ParseError> {
    validate(&spec.into()).map_err(|errors| ParseError::Invalid {
        errors: errors.into_iter().map(Into::into).collect(),
    })
}

pub(crate) fn parse(json: &str) -> Result<Spec, ParseError> {
    let (spec, unknown) = read(json)?;
    with_unknown(unknown, validated(spec))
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
