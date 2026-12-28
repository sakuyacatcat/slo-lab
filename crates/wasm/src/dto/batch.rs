//! field の名前は、誤りの場所が使う名前と同じにする。変えると、画面が場所から項目を引けない。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{FaultBounds, FaultsPerYear, Number, Scenario};

/// batch テンプレートの入力。利用者の言葉で書く。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, TS)]
pub struct BatchInput {
    #[ts(type = "number")]
    pub records: Number,
    #[ts(type = "number")]
    pub workers: Number,
    /// Worker 1 台が 1 秒に処理する records の数。
    pub records_per_second: f64,
    /// `null` は checkpoint なし。
    #[ts(type = "number | null")]
    pub checkpoint_interval: Option<Number>,
    /// `deadline` と同じ原点 (その日の 0 時) から数えた秒数。
    pub start: f64,
    pub deadline: f64,
    /// `null` は、Item の処理時間の 1.1 倍と 120 秒の長いほう。
    pub visibility_timeout: Option<f64>,
    #[ts(type = "number")]
    pub max_attempts: Number,
    pub idempotent_write: bool,
    /// Storage に書き込む前に、Queue に ack を返す。
    ///
    /// この項目のない入力は `false` として読む。項目を足す前に渡された URL を、そのまま開けるようにする。
    #[serde(default)]
    pub ack_before_write: bool,
    /// Item の処理時間が、指数分布でばらつく。この項目のない入力は `false` として読む。
    #[serde(default)]
    pub varying_service: bool,
    /// 走らせる場面。`null` か、この項目のない入力は、テンプレートの 2 つの場面として読む。
    /// 応答の入力には、いつも場面を書く。
    pub scenarios: Option<Vec<Scenario>>,
    /// 検査器が調べる障害の回数の上限。`null` か、この項目のない入力は、テンプレートの上限として読む。
    /// 応答の入力には、いつも上限を書く。
    pub faults: Option<FaultBounds>,
    /// 期限に間に合う実行の割合の目標。0 以上 1 以下。書かなければ、どの場面でも間に合うことを求める。
    /// 書かないときは、JSON にも出さない。項目を足す前の URL と、同じ JSON になる。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub on_time: Option<f64>,
    /// 障害が 1 年に起きる見込みの回数。書かなければ、見積もらない。書かないときは、JSON にも出さない。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub faults_per_year: Option<FaultsPerYear>,
}
