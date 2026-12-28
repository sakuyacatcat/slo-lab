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
    let unknown = unknown_fields(json, &value)?;
    Ok((value, unknown))
}

/// 入力に書いてあるのに、読んだ値には現れない項目の場所。項目の名前の順に並ぶ。
///
/// 読んだ値を JSON に書き戻し、入力と突き合わせる。読むときに捨てた項目は、書き戻した JSON にない。
/// 項目の一覧を別に持たないので、型に項目を足しても、ここを直さなくてよい。
///
/// 書いた形と、書き戻した形が違えば、`ParseError::WrongShape` を返す。オブジェクトの代わりに並びを書いた入力や、
/// 種類の名前の代わりに番号を書いた入力は、読めてしまうが、書いたとおりには読んでいない (ADR-0059)。
fn unknown_fields<T: Input>(json: &str, value: &T) -> Result<Vec<SpecError>, ParseError> {
    // どちらも、上の `from_str` が通った入力では失敗しない。
    let (Ok(written), Ok(read)) = (
        serde_json::from_str::<Value>(json),
        serde_json::to_value(value),
    ) else {
        return Ok(Vec::new());
    };
    let mut missing = Vec::new();
    if !collect_unknown(&written, &read, "", &mut missing) {
        return Err(ParseError::WrongShape);
    }
    Ok(missing
        .into_iter()
        .map(|(path, written)| {
            let path = path
                .strip_prefix(T::PREFIX)
                .map_or(path.clone(), str::to_owned);
            (path, written)
        })
        // 書かなくてもよい項目に `null` を書いた入力は、書かなかったのと同じである。書き戻した JSON には現れない。
        // `null` でない値が現れないなら、その項目は、そこでは読まれていない。
        .filter(|(path, written)| {
            !(written.is_null() && T::OPTIONAL.contains(&without_indices(path).as_str()))
        })
        .map(|(path, _)| SpecError {
            path,
            violation: Violation::UnknownField,
        })
        .collect())
}

/// 場所から、並びの添字を除く。`slos[0].on_time` は `slos[].on_time` になる。項目の名前の中の数字は、残す。
fn without_indices(path: &str) -> String {
    let mut bare = String::new();
    let mut in_index = false;
    for letter in path.chars() {
        match letter {
            '[' => {
                in_index = true;
                bare.push(letter);
            }
            ']' => {
                in_index = false;
                bare.push(letter);
            }
            _ if in_index => {}
            _ => bare.push(letter),
        }
    }
    bare
}

/// `written` にあって `read` にない項目の場所と、書いてあった値を、`missing` に足す。場所は `scenarios[2].faults[0].at` の形で書く。
/// 書いた形と読んだ形が合わないところがあれば、`false` を返す。
fn collect_unknown<'a>(
    written: &'a Value,
    read: &Value,
    here: &str,
    missing: &mut Vec<(String, &'a Value)>,
) -> bool {
    match (written, read) {
        (Value::Object(written), Value::Object(read)) => {
            let mut same = true;
            for (key, value) in written {
                let path = if here.is_empty() {
                    key.clone()
                } else {
                    format!("{here}.{key}")
                };
                match read.get(key) {
                    Some(known) => same &= collect_unknown(value, known, &path, missing),
                    None => missing.push((path, value)),
                }
            }
            same
        }
        (Value::Array(written), Value::Array(read)) => {
            let mut same = written.len() == read.len();
            for (index, (value, known)) in written.iter().zip(read).enumerate() {
                same &= collect_unknown(value, known, &format!("{here}[{index}]"), missing);
            }
            same
        }
        // 書かなくてもよい項目の `null` は、既定の値に読まれることがある。
        (Value::Null, _) => true,
        (Value::Bool(_), Value::Bool(_))
        | (Value::Number(_), Value::Number(_))
        | (Value::String(_), Value::String(_)) => true,
        _ => false,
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
