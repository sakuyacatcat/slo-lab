use slo_model::Seconds;

/// 場面 1 つを走らせた結果。
#[derive(Clone, Debug, PartialEq)]
pub enum Simulated {
    Open {
        /// 到着を受け付けた秒数。
        observed_seconds: u32,
        counts: Counts,
        /// 障害のない場面では `None`。
        incident: Option<Incident>,
    },
    /// `Sweep` のある場面では、どの数も、試した時刻の中で最悪の値。別々の時刻の値でありうる。
    Backlog {
        counts: Counts,
        completion: Completion,
        /// `Sweep` の障害ごとに 1 つ、場面に書いた順。完了がいちばん遅くなった組の、障害の時刻。
        /// 同じ遅さの組がいくつもあれば、先に試した組。`Sweep` がなければ空。
        worst_fault_times: Vec<Seconds>,
        /// `Sweep` の時刻の組ごとの完了。試した順。障害の時刻を、実行のあいだに等しく散らした結果である。
        /// `Sweep` がないか、障害なしでも完了しなければ空。
        swept: Vec<Completion>,
    },
}

/// 1 回の実行の件数。
#[derive(Clone, Debug, PartialEq)]
pub struct Counts {
    /// 到着した Item。
    pub arrivals: u32,
    pub succeeded: u32,
    pub gave_up: u32,
    /// 実行の終わりまでに結末が決まらなかった Item。
    pub pending: u32,
    /// 応答中の node に残った、2 回目以降の effect。
    pub duplicates: u32,
    /// 成功したのに effect が失われた Item。
    pub lost: u32,
    /// `Slo::Latency` ごとに 1 つ。`Spec` に書いた順。
    pub within: Vec<Within>,
    /// 生きている attempt に timeout が起きた回数。0 でなければ、`Timely` の仮定が破れている。
    pub live_timeouts: u32,
}

/// 到着から `threshold` 以内に成功した Item。割合の分母は `Counts::arrivals`。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Within {
    pub threshold: Seconds,
    pub succeeded: u32,
}

/// 障害のある `Open` の場面を、障害だけを除いた同じ seed の実行と比べた結果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Incident {
    /// 障害がなくても失敗した Item。同じ Item が同じ時刻に到着するので、分母は同じ `Counts::arrivals`。
    pub baseline_failures: u32,
    pub recovery: Recovery,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Recovery {
    /// 最後の障害から `after` たったあとは、障害なしより失敗の多い秒がない。30 秒以上続くことを確かめた。
    ///
    /// 障害がなくても失敗が続く負荷では、どちらも同じだけ失敗していても回復とみなす。
    /// `Incident::baseline_failures` と合わせて読む。
    Recovered {
        after: Seconds,
        /// それまでに、障害なしより多く失敗した Item。
        extra_failures: u32,
    },
    /// `RunLimit` の秒数まで走らせても、回復を確かめられなかった。
    DoesNotRecover,
    /// 最後の障害のあと 240 秒を見届ける前に、`RunLimit` に届いた。到着の件数の上限でも、秒数の上限でもこう答える。
    /// 回復するかどうかは分からない (ADR-0038、ADR-0053)。
    CutShort,
    /// 最後の障害の時刻より前に `RunLimit` に届いた。その障害の影響は分からない。
    FaultNotReached,
}

/// 全 Item が成功して終わる時刻。`Workload::Backlog` の `start` と同じ原点から数える。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Completion {
    At(Seconds),
    /// 全 Item が成功したが、`Seconds` の上限の 365 日を過ぎていた。
    AfterMaxSeconds,
    /// 成功しない Item が残った。
    Never,
}
